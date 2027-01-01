// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A vault that hides nothing, and only checks which keys it has.

use alkanet_crypto_core::{CryptoError, Drawer, Random, Vault};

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

/// Remembers which drawers exist, so that tests see when a key is missing. A key is one number for all drawers, and
/// a passphrase is one byte.
#[derive(Debug)]
pub struct Glass {
    passphrase: u8,
    key: u8,
    old: Option<u8>,
    drawers: Vec<Drawer>,
}

impl Glass {
    /// With the first passphrase.
    pub fn unlock(locked: Option<&[u8]>) -> Result<Self, CryptoError> {
        Self::unlock_with(0, locked)
    }

    pub fn unlock_with(passphrase: u8, locked: Option<&[u8]>) -> Result<Self, CryptoError> {
        let Some(locked) = locked else {
            return Ok(Self {
                passphrase,
                key: 0,
                old: None,
                drawers: vec![Drawer::DEVICE],
            });
        };
        let Some(([given, key, changing, old], drawers)) = locked.split_first_chunk() else {
            return Err(CryptoError::Invalid);
        };
        if *given != passphrase {
            return Err(CryptoError::Invalid);
        }
        let (drawers, _) = drawers.as_chunks();
        Ok(Self {
            passphrase,
            key: *key,
            old: (*changing == 1).then_some(*old),
            drawers: drawers.iter().copied().map(Drawer).collect(),
        })
    }

    /// Unlocks with one passphrase, and returns a vault for another, with a new key.
    pub fn renew(locked: &[u8], from: u8, to: u8) -> Result<Self, CryptoError> {
        let old = Self::unlock_with(from, Some(locked))?;
        Ok(Self {
            passphrase: to,
            key: old.key.wrapping_add(1),
            old: Some(old.key),
            drawers: old.drawers,
        })
    }

    fn check(&self, drawer: Drawer) -> Result<(), CryptoError> {
        let known = self.drawers.contains(&drawer);
        known.then_some(()).ok_or(CryptoError::Invalid)
    }
}

impl Vault for Glass {
    fn drawers(&self) -> Vec<Drawer> {
        self.drawers.clone()
    }

    fn add(&mut self, random: &mut dyn Random) -> Drawer {
        let mut name = [0; 16];
        random.fill(&mut name);
        self.drawers.push(Drawer(name));
        Drawer(name)
    }

    fn remove(&mut self, drawer: Drawer) {
        self.drawers.retain(|known| *known != drawer);
    }

    fn lock(&self, _: &mut dyn Random) -> Result<Vec<u8>, CryptoError> {
        let start = [
            self.passphrase,
            self.key,
            u8::from(self.old.is_some()),
            self.old.unwrap_or(0),
        ];
        let drawers = self.drawers.iter().flat_map(|drawer| drawer.0);
        Ok(start.into_iter().chain(drawers).collect())
    }

    fn seal(
        &self,
        drawer: Drawer,
        place: &[u8],
        content: &[u8],
        _: &mut dyn Random,
    ) -> Result<Vec<u8>, CryptoError> {
        self.check(drawer)?;
        Ok([&[self.key], place, content].concat())
    }

    fn open(&self, drawer: Drawer, place: &[u8], sealed: &[u8]) -> Result<Vec<u8>, CryptoError> {
        self.check(drawer)?;
        let (key, rest) = sealed.split_first().ok_or(CryptoError::Invalid)?;
        if *key != self.key && Some(*key) != self.old {
            return Err(CryptoError::Invalid);
        }
        let content = rest.strip_prefix(place);
        content.map(<[u8]>::to_vec).ok_or(CryptoError::Invalid)
    }

    fn is_changing(&self) -> bool {
        self.old.is_some()
    }

    fn finish_change(&mut self) {
        self.old = None;
    }
}
