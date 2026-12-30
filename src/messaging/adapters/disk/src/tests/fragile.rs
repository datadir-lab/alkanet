// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A computer that loses power.

use crate::files::{Folder, KeyFile};
use redb::{BackendError, Database, DatabaseError, StorageBackend};
use std::collections::BTreeMap;
use std::io;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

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

/// The contents of one file.
#[derive(Debug, Default)]
struct Contents {
    /// What programs see.
    seen: Vec<u8>,
    /// What is certainly on the disk.
    safe: Vec<u8>,
    /// What the system has not promised to keep yet.
    waiting: Vec<Write>,
}

/// Which file each name points to.
type Names = BTreeMap<bool, usize>;

#[derive(Debug)]
struct Parts {
    files: Vec<Contents>,
    /// Names in the folder, by whether they are the next database.
    names: Names,
    safe_names: Names,
    /// Changes to the folder that are not synced, in order. A power failure keeps some of the first ones.
    waiting_names: Vec<Names>,
    keys: Option<Vec<u8>>,
    /// Writes until the power fails.
    left: usize,
    failed: bool,
    /// Bytes that fit on the disk.
    room: usize,
    luck: test_support::random::Random,
}

impl Parts {
    fn rename(&mut self, names: Names) {
        self.names.clone_from(&names);
        self.waiting_names.push(names);
    }
}

/// Memory that behaves like a disk with a folder, a key file and two databases. Clones are the same disk.
#[derive(Clone, Debug)]
pub struct Hardware(Arc<Mutex<Parts>>);

impl Hardware {
    /// The power fails after this many writes.
    pub fn new(seed: u64, writes: usize) -> Self {
        let names = Names::from([(false, 0)]);
        Self(Arc::new(Mutex::new(Parts {
            files: vec![Contents::default()],
            names: names.clone(),
            safe_names: names,
            waiting_names: Vec::new(),
            keys: None,
            left: writes,
            failed: false,
            room: usize::MAX,
            luck: test_support::random::Random::new(seed * 10_000 + writes as u64 % 10_000),
        })))
    }

    pub fn power_failed(&self) -> bool {
        self.parts().failed
    }

    /// The power is back, for good. Of the writes that were not synced, any may be lost.
    pub fn restart(&self) {
        let mut parts = self.parts();
        let Parts { files, luck, .. } = &mut *parts;
        for file in files {
            for write in std::mem::take(&mut file.waiting) {
                if luck.chance(50) {
                    write.apply(&mut file.safe);
                }
            }
            file.seen = file.safe.clone();
        }
        let waiting = std::mem::take(&mut parts.waiting_names);
        let kept = (0..waiting.len()).filter(|_| parts.luck.chance(50)).count();
        if let Some(names) = kept.checked_sub(1).and_then(|last| waiting.get(last)) {
            parts.safe_names = names.clone();
        }
        parts.names = parts.safe_names.clone();
        parts.left = usize::MAX;
        parts.failed = false;
    }

    /// The power fails after this many more writes.
    pub fn restart_after(&self, writes: usize) {
        self.parts().left = writes;
    }

    pub fn lose_keys(&self) {
        self.parts().keys = None;
    }

    pub fn lose_database(&self) {
        let mut parts = self.parts();
        let file = parts.names[&false];
        parts.files[file].seen.clear();
    }

    /// Only this many more bytes fit on the disk.
    pub fn fill(&self, room: usize) {
        let mut parts = self.parts();
        let used: usize = parts.files.iter().map(|file| file.seen.len()).sum();
        parts.room = used + room;
    }

    pub fn keys(&self) -> Option<Vec<u8>> {
        self.parts().keys.clone()
    }

    /// What programs see in the database, or in the next one.
    pub fn bytes(&self, next: bool) -> Option<Vec<u8>> {
        let parts = self.parts();
        let file = *parts.names.get(&next)?;
        Some(parts.files[file].seen.clone())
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

    fn file(&self, next: bool) -> File {
        let mut parts = self.parts();
        if let Some(file) = parts.names.get(&next) {
            return File(self.clone(), *file);
        }
        parts.files.push(Contents::default());
        let file = parts.files.len() - 1;
        let mut names = parts.names.clone();
        names.insert(next, file);
        parts.rename(names);
        File(self.clone(), file)
    }

    fn sync_names(&self) -> io::Result<()> {
        let mut parts = self.powered()?;
        parts.safe_names = parts.names.clone();
        parts.waiting_names.clear();
        Ok(())
    }
}

/// One file of the hardware, whatever its name is.
#[derive(Clone, Debug)]
pub struct File(Hardware, usize);

impl File {
    fn change(&self, write: Write) -> Result<(), BackendError> {
        let mut parts = self.0.powered()?;
        let mut grown = parts.files[self.1].seen.clone();
        write.apply(&mut grown);
        let others: usize = parts
            .files
            .iter()
            .map(|file| file.seen.len())
            .sum::<usize>()
            - parts.files[self.1].seen.len();
        if others + grown.len() > parts.room {
            return Err(io::Error::other("the disk is full").into());
        }
        parts.files[self.1].seen = grown;
        parts.files[self.1].waiting.push(write);
        Ok(())
    }
}

fn size(value: u64) -> usize {
    usize::try_from(value).expect("test files are small")
}

impl StorageBackend for File {
    fn len(&self) -> Result<u64, BackendError> {
        Ok(self.0.parts().files[self.1].seen.len() as u64)
    }

    fn read(&self, offset: u64, out: &mut [u8]) -> Result<(), BackendError> {
        let start = size(offset);
        let parts = self.0.parts();
        let found = parts.files[self.1].seen.get(start..start + out.len());
        out.copy_from_slice(found.ok_or_else(|| io::Error::other("past the end"))?);
        Ok(())
    }

    fn set_len(&self, len: u64) -> Result<(), BackendError> {
        self.change(Write::Length(size(len)))
    }

    fn sync_data(&self) -> Result<(), BackendError> {
        let mut parts = self.0.powered()?;
        let file = &mut parts.files[self.1];
        file.safe = file.seen.clone();
        file.waiting.clear();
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

impl Folder for Hardware {
    fn database(&self, next: bool) -> Result<Database, DatabaseError> {
        if next && !self.parts().names.contains_key(&true) {
            self.file(true);
            self.sync_names()?;
        }
        let mut builder = Database::builder();
        builder
            .set_cache_size(crate::CACHE)
            .create_with_backend(self.file(next))
    }

    fn clear(&self) -> io::Result<()> {
        self.file(false).set_len(0).map_err(io::Error::other)
    }

    fn has_next(&self) -> io::Result<bool> {
        Ok(self.parts().names.contains_key(&true))
    }

    fn remove_next(&mut self) -> io::Result<()> {
        {
            let mut parts = self.powered()?;
            let mut names = parts.names.clone();
            if names.remove(&true).is_none() {
                return Ok(());
            }
            parts.rename(names);
        }
        self.sync_names()
    }

    fn promote(&mut self) -> io::Result<()> {
        {
            let mut parts = self.powered()?;
            let mut names = parts.names.clone();
            let next = names
                .remove(&true)
                .ok_or_else(|| io::Error::other("no next file"))?;
            names.insert(false, next);
            parts.rename(names);
        }
        self.sync_names()
    }
}
