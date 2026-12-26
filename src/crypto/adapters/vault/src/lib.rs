// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Protects what is saved on the device with a passphrase. See ADR-0021.

mod cipher;
mod passphrase;

pub use passphrase::{Cost, MIN_PASSPHRASE};

use crate::cipher::Key;
use alkanet_crypto_core::{CryptoError, Drawer, Random, Vault};
use alkanet_envelope_core::{FormatError, Reader, Writer};
use std::collections::BTreeMap;
use zeroize::Zeroizing;

const VERSION: u8 = 1;
const ENTRY: usize = 48;

/// One random key for each drawer. A key made from the passphrase encrypts them all.
pub struct PassphraseVault {
    /// How the passphrase becomes a key. It is saved in the open.
    header: Vec<u8>,
    outer: Key,
    keys: BTreeMap<Drawer, Key>,
}

impl PassphraseVault {
    /// Creates a vault with new keys. Apps use [`Cost::STANDARD`].
    ///
    /// # Errors
    /// If the passphrase is shorter than [`MIN_PASSPHRASE`].
    pub fn create(
        passphrase: &str,
        cost: Cost,
        random: &mut dyn Random,
    ) -> Result<Self, CryptoError> {
        if !passphrase::is_long_enough(passphrase) {
            return Err(CryptoError::ShortPassphrase);
        }
        let mut salt = [0; 16];
        random.fill(&mut salt);
        Ok(Self {
            header: write_header(salt, cost),
            outer: passphrase::derive(passphrase, salt, cost)?,
            keys: BTreeMap::from([(Drawer::DEVICE, cipher::new_key(random))]),
        })
    }

    /// Opens what [`Vault::lock`] returned.
    ///
    /// # Errors
    /// [`CryptoError::Invalid`] if the passphrase is wrong or the bytes are damaged. Nobody can tell which.
    pub fn unlock(locked: &[u8], passphrase: &str) -> Result<Self, CryptoError> {
        let (salt, cost, sealed) = read_header(locked).map_err(|_| CryptoError::Invalid)?;
        let header = write_header(salt, cost);
        let outer = passphrase::derive(passphrase, salt, cost)?;
        let keys = Zeroizing::new(cipher::open(&outer, &header, sealed)?);
        let (entries, []) = keys.as_chunks::<ENTRY>() else {
            return Err(CryptoError::Invalid);
        };
        let keys: BTreeMap<_, _> = entries.iter().map(read_entry).collect();
        if !keys.contains_key(&Drawer::DEVICE) {
            return Err(CryptoError::Invalid);
        }
        Ok(Self {
            header,
            outer,
            keys,
        })
    }

    fn key(&self, drawer: Drawer) -> Result<&Key, CryptoError> {
        self.keys.get(&drawer).ok_or(CryptoError::Invalid)
    }
}

impl Vault for PassphraseVault {
    fn drawers(&self) -> Vec<Drawer> {
        self.keys.keys().copied().collect()
    }

    fn add(&mut self, random: &mut dyn Random) -> Drawer {
        let mut name = [0; 16];
        random.fill(&mut name);
        let drawer = Drawer(name);
        self.keys.insert(drawer, cipher::new_key(random));
        drawer
    }

    fn remove(&mut self, drawer: Drawer) {
        if drawer != Drawer::DEVICE {
            self.keys.remove(&drawer);
        }
    }

    fn lock(&self, random: &mut dyn Random) -> Result<Vec<u8>, CryptoError> {
        // Reserved up front, because growing would leave copies of the keys in memory.
        let mut keys = Zeroizing::new(Vec::with_capacity(self.keys.len() * ENTRY));
        for (drawer, key) in &self.keys {
            keys.extend(drawer.0);
            keys.extend(key.as_slice());
        }
        let sealed = cipher::seal(&self.outer, &self.header, &keys, random)?;
        Ok([self.header.as_slice(), &sealed].concat())
    }

    fn seal(
        &self,
        drawer: Drawer,
        place: &[u8],
        content: &[u8],
        random: &mut dyn Random,
    ) -> Result<Vec<u8>, CryptoError> {
        cipher::seal(self.key(drawer)?, place, content, random)
    }

    fn open(&self, drawer: Drawer, place: &[u8], sealed: &[u8]) -> Result<Vec<u8>, CryptoError> {
        cipher::open(self.key(drawer)?, place, sealed)
    }
}

fn read_entry(entry: &[u8; ENTRY]) -> (Drawer, Key) {
    let mut drawer = Drawer([0; 16]);
    let mut key = Key::default();
    drawer.0.copy_from_slice(&entry[..16]);
    key.copy_from_slice(&entry[16..]);
    (drawer, key)
}

fn write_header(salt: [u8; 16], cost: Cost) -> Vec<u8> {
    let header = Writer::new().byte(VERSION).fixed(&salt);
    [cost.memory, cost.passes, cost.lanes]
        .into_iter()
        .fold(header, |header, value| header.fixed(&value.to_be_bytes()))
        .finish()
}

fn read_header(locked: &[u8]) -> Result<([u8; 16], Cost, &[u8]), FormatError> {
    let mut reader = Reader::new(locked);
    reader.version(VERSION)?;
    let salt = reader.fixed()?;
    let cost = Cost {
        memory: u32::from_be_bytes(reader.fixed()?),
        passes: u32::from_be_bytes(reader.fixed()?),
        lanes: u32::from_be_bytes(reader.fixed()?),
    };
    Ok((salt, cost, reader.rest()))
}
