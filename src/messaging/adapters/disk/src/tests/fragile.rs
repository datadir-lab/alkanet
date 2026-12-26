// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A computer that loses power, and a vault that hides nothing.

use crate::files::KeyFile;
use alkanet_crypto_core::{CryptoError, Drawer, Random, Vault};
use redb::{BackendError, StorageBackend};
use std::io;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub struct Seeded(test_support::random::Random);

impl Seeded {
    pub const fn new(seed: u64) -> Self {
        Self(test_support::random::Random::new(seed))
    }
}

impl Random for Seeded {
    fn fill(&mut self, bytes: &mut [u8]) {
        self.0.fill(bytes);
    }
}

/// Only remembers which drawers exist, so that tests see when a key is missing.
#[derive(Debug)]
pub struct Glass(Vec<Drawer>);

impl Glass {
    #[expect(
        clippy::unnecessary_wraps,
        reason = "real vaults can refuse to be unlocked"
    )]
    pub fn unlock(locked: Option<&[u8]>) -> Result<Self, CryptoError> {
        let Some(locked) = locked else {
            return Ok(Self(vec![Drawer::DEVICE]));
        };
        let (drawers, _) = locked.as_chunks();
        Ok(Self(drawers.iter().copied().map(Drawer).collect()))
    }

    fn check(&self, drawer: Drawer) -> Result<(), CryptoError> {
        let known = self.0.contains(&drawer);
        known.then_some(()).ok_or(CryptoError::Invalid)
    }
}

impl Vault for Glass {
    fn drawers(&self) -> Vec<Drawer> {
        self.0.clone()
    }

    fn add(&mut self, random: &mut dyn Random) -> Drawer {
        let mut name = [0; 16];
        random.fill(&mut name);
        self.0.push(Drawer(name));
        Drawer(name)
    }

    fn remove(&mut self, drawer: Drawer) {
        self.0.retain(|known| *known != drawer);
    }

    fn lock(&self, _: &mut dyn Random) -> Result<Vec<u8>, CryptoError> {
        Ok(self.0.iter().flat_map(|drawer| drawer.0).collect())
    }

    fn seal(
        &self,
        drawer: Drawer,
        place: &[u8],
        content: &[u8],
        _: &mut dyn Random,
    ) -> Result<Vec<u8>, CryptoError> {
        self.check(drawer)?;
        Ok([place, content].concat())
    }

    fn open(&self, drawer: Drawer, place: &[u8], sealed: &[u8]) -> Result<Vec<u8>, CryptoError> {
        self.check(drawer)?;
        let content = sealed.strip_prefix(place);
        content.map(<[u8]>::to_vec).ok_or(CryptoError::Invalid)
    }
}

#[derive(Clone, Debug)]
enum Write {
    Bytes(usize, Vec<u8>),
    Length(usize),
}

impl Write {
    fn apply(&self, file: &mut Vec<u8>) {
        match self {
            Self::Length(length) => file.resize(*length, 0),
            Self::Bytes(at, bytes) => {
                let end = at + bytes.len();
                if file.len() < end {
                    file.resize(end, 0);
                }
                file[*at..end].copy_from_slice(bytes);
            }
        }
    }
}

#[derive(Debug)]
struct Parts {
    /// What programs see.
    seen: Vec<u8>,
    /// What is certainly on the disk.
    safe: Vec<u8>,
    /// What the system has not promised to keep yet.
    waiting: Vec<Write>,
    keys: Option<Vec<u8>>,
    /// Writes until the power fails.
    left: usize,
    failed: bool,
    luck: test_support::random::Random,
}

/// Memory that behaves like a disk. Clones are the same disk.
#[derive(Clone, Debug)]
pub struct Hardware(Arc<Mutex<Parts>>);

impl Hardware {
    /// The power fails after this many writes.
    pub fn new(seed: u64, writes: usize) -> Self {
        Self(Arc::new(Mutex::new(Parts {
            seen: Vec::new(),
            safe: Vec::new(),
            waiting: Vec::new(),
            keys: None,
            left: writes,
            failed: false,
            luck: test_support::random::Random::new(seed * 10_000 + writes as u64 % 10_000),
        })))
    }

    pub fn power_failed(&self) -> bool {
        self.parts().failed
    }

    /// The power is back, for good. Of the writes that were not synced, any may be lost.
    pub fn restart(&self) {
        let mut parts = self.parts();
        for write in std::mem::take(&mut parts.waiting) {
            if parts.luck.chance(50) {
                write.apply(&mut parts.safe);
            }
        }
        parts.seen = parts.safe.clone();
        parts.left = usize::MAX;
        parts.failed = false;
    }

    pub fn lose_keys(&self) {
        self.parts().keys = None;
    }

    pub fn lose_database(&self) {
        self.parts().seen.clear();
    }

    fn parts(&self) -> MutexGuard<'_, Parts> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Uses some power for a write.
    fn powered(&self) -> io::Result<MutexGuard<'_, Parts>> {
        let mut parts = self.parts();
        if parts.left == 0 {
            parts.failed = true;
            return Err(io::Error::other("the power failed"));
        }
        parts.left -= 1;
        Ok(parts)
    }

    fn change(&self, write: Write) -> Result<(), BackendError> {
        let mut parts = self.powered()?;
        write.apply(&mut parts.seen);
        parts.waiting.push(write);
        Ok(())
    }
}

fn size(value: u64) -> usize {
    usize::try_from(value).expect("test files are small")
}

impl StorageBackend for Hardware {
    fn len(&self) -> Result<u64, BackendError> {
        Ok(self.parts().seen.len() as u64)
    }

    fn read(&self, offset: u64, out: &mut [u8]) -> Result<(), BackendError> {
        let start = size(offset);
        let parts = self.parts();
        let found = parts.seen.get(start..start + out.len());
        out.copy_from_slice(found.ok_or_else(|| io::Error::other("past the end"))?);
        Ok(())
    }

    fn set_len(&self, len: u64) -> Result<(), BackendError> {
        self.change(Write::Length(size(len)))
    }

    fn sync_data(&self) -> Result<(), BackendError> {
        let mut parts = self.powered()?;
        parts.safe = parts.seen.clone();
        parts.waiting.clear();
        Ok(())
    }

    fn write(&self, offset: u64, data: &[u8]) -> Result<(), BackendError> {
        self.change(Write::Bytes(size(offset), data.to_vec()))
    }
}

impl KeyFile for Hardware {
    fn read(&self) -> io::Result<Option<Vec<u8>>> {
        Ok(self.parts().keys.clone())
    }

    /// The power can fail before or after the system replaced the file.
    fn replace(&mut self, keys: &[u8]) -> io::Result<()> {
        drop(self.powered()?);
        self.parts().keys = Some(keys.to_vec());
        drop(self.powered()?);
        Ok(())
    }
}
