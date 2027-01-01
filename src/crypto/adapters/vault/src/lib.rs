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

/// Each entry is a drawer and its key.
const VERSION: u8 = 1;
/// Each entry is a drawer, its key and its old key, while a passphrase change is not finished. See ADR-0059.
const CHANGING: u8 = 2;
const ENTRY: usize = 48;
/// The place of slots for the keychain of the system. See ADR-0070.
const SLOT: &[u8] = b"alkanet system unlock v1";
const CHANGING_ENTRY: usize = 80;

/// One random key for each drawer. A key made from the passphrase encrypts them all.
pub struct PassphraseVault {
    /// How the passphrase becomes a key. It is saved in the open.
    header: Vec<u8>,
    outer: Key,
    keys: BTreeMap<Drawer, Key>,
    /// The keys before a passphrase change, until it is finished. Empty otherwise.
    old: BTreeMap<Drawer, Key>,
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
            header: write_header(VERSION, salt, cost),
            outer: passphrase::derive(passphrase, salt, cost)?,
            keys: BTreeMap::from([(Drawer::DEVICE, cipher::new_key(random))]),
            old: BTreeMap::new(),
        })
    }

    /// A vault for a new passphrase, with a new random key for every drawer. It keeps the current keys as old ones,
    /// so that it opens what they sealed until [`Vault::finish_change`]. See ADR-0059.
    ///
    /// # Errors
    /// If the passphrase is shorter than [`MIN_PASSPHRASE`], or the last change is not finished.
    pub fn renew(
        &self,
        passphrase: &str,
        cost: Cost,
        random: &mut dyn Random,
    ) -> Result<Self, CryptoError> {
        // Its old keys would be lost, and with them what they sealed.
        if self.is_changing() {
            return Err(CryptoError::Invalid);
        }
        let mut renewed = Self::create(passphrase, cost, random)?;
        renewed.keys = (self.keys.keys())
            .map(|drawer| (*drawer, cipher::new_key(random)))
            .collect();
        renewed.old.clone_from(&self.keys);
        Ok(renewed)
    }

    /// Opens what [`Vault::lock`] returned.
    ///
    /// # Errors
    /// [`CryptoError::Invalid`] if the passphrase is wrong or the bytes are damaged. Nobody can tell which.
    pub fn unlock(locked: &[u8], passphrase: &str) -> Result<Self, CryptoError> {
        let (_, salt, cost, _) = read_header(locked).map_err(|_| CryptoError::Invalid)?;
        Self::open_with(locked, passphrase::derive(passphrase, salt, cost)?)
    }

    /// Seals the key made from the passphrase with a key from the keychain of the system, for
    /// [`PassphraseVault::unlock_with_system`]. The slot is tied to this key file: a new passphrase needs a new slot.
    /// See ADR-0070.
    ///
    /// # Errors
    /// If sealing fails.
    pub fn system_slot(
        &self,
        system: &[u8; 32],
        random: &mut dyn Random,
    ) -> Result<Vec<u8>, CryptoError> {
        let system = Key::from(*system);
        cipher::seal(
            &system,
            &slot_place(&self.header),
            self.outer.as_slice(),
            random,
        )
    }

    /// Opens what [`Vault::lock`] returned with a slot from [`PassphraseVault::system_slot`] and its key.
    ///
    /// # Errors
    /// [`CryptoError::Invalid`] if the key is wrong, the slot belongs to another key file or passphrase, or the bytes
    /// are damaged. Nobody can tell which.
    pub fn unlock_with_system(
        locked: &[u8],
        slot: &[u8],
        system: &[u8; 32],
    ) -> Result<Self, CryptoError> {
        let (_, salt, cost, _) = read_header(locked).map_err(|_| CryptoError::Invalid)?;
        let place = slot_place(&write_header(VERSION, salt, cost));
        let outer = Zeroizing::new(cipher::open(&Key::from(*system), &place, slot)?);
        let outer: [u8; 32] = outer
            .as_slice()
            .try_into()
            .map_err(|_| CryptoError::Invalid)?;
        Self::open_with(locked, Key::from(outer))
    }

    /// Opens the key file with the key made from the passphrase.
    fn open_with(locked: &[u8], outer: Key) -> Result<Self, CryptoError> {
        let (version, salt, cost, sealed) =
            read_header(locked).map_err(|_| CryptoError::Invalid)?;
        let header = write_header(version, salt, cost);
        let content = Zeroizing::new(cipher::open(&outer, &header, sealed)?);
        let (mut keys, mut old) = (BTreeMap::new(), BTreeMap::new());
        if version == CHANGING {
            let (entries, []) = content.as_chunks::<CHANGING_ENTRY>() else {
                return Err(CryptoError::Invalid);
            };
            for entry in entries {
                let (drawer, rest) = entry.split_at(16);
                let (key, old_key) = rest.split_at(32);
                keys.insert(read_drawer(drawer), read_key(key));
                old.insert(read_drawer(drawer), read_key(old_key));
            }
        } else {
            let (entries, []) = content.as_chunks::<ENTRY>() else {
                return Err(CryptoError::Invalid);
            };
            for entry in entries {
                let (drawer, key) = entry.split_at(16);
                keys.insert(read_drawer(drawer), read_key(key));
            }
        }
        if !keys.contains_key(&Drawer::DEVICE) {
            return Err(CryptoError::Invalid);
        }
        // A version 1 header, so that the next lock writes version 1 again once the change is finished.
        let header = write_header(VERSION, salt, cost);
        Ok(Self {
            header,
            outer,
            keys,
            old,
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
        let key = cipher::new_key(random);
        if self.is_changing() {
            // Every entry of a changing key file has an old key. Nothing was sealed with this one before.
            self.old.insert(drawer, key.clone());
        }
        self.keys.insert(drawer, key);
        drawer
    }

    fn remove(&mut self, drawer: Drawer) {
        if drawer != Drawer::DEVICE {
            self.keys.remove(&drawer);
            self.old.remove(&drawer);
        }
    }

    fn lock(&self, random: &mut dyn Random) -> Result<Vec<u8>, CryptoError> {
        let changing = self.is_changing();
        let (version, size) = if changing {
            (CHANGING, CHANGING_ENTRY)
        } else {
            (VERSION, ENTRY)
        };
        let header = [&[version], &self.header[1..]].concat();
        // Reserved up front, because growing would leave copies of the keys in memory.
        let mut keys = Zeroizing::new(Vec::with_capacity(self.keys.len() * size));
        for (drawer, key) in &self.keys {
            keys.extend(drawer.0);
            keys.extend(key.as_slice());
            if changing {
                keys.extend(self.old.get(drawer).ok_or(CryptoError::Invalid)?.as_slice());
            }
        }
        let sealed = cipher::seal(&self.outer, &header, &keys, random)?;
        Ok([header.as_slice(), &sealed].concat())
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
        let opened = cipher::open(self.key(drawer)?, place, sealed);
        match self.old.get(&drawer) {
            Some(old) if opened.is_err() => cipher::open(old, place, sealed),
            _ => opened,
        }
    }

    fn is_changing(&self) -> bool {
        !self.old.is_empty()
    }

    fn finish_change(&mut self) {
        self.old.clear();
    }
}

/// Where a slot belongs: to the place of slots, and to one key file and its passphrase.
fn slot_place(header: &[u8]) -> Vec<u8> {
    [SLOT, header].concat()
}

fn read_drawer(bytes: &[u8]) -> Drawer {
    let mut drawer = Drawer([0; 16]);
    drawer.0.copy_from_slice(bytes);
    drawer
}

fn read_key(bytes: &[u8]) -> Key {
    let mut key = Key::default();
    key.copy_from_slice(bytes);
    key
}

fn write_header(version: u8, salt: [u8; 16], cost: Cost) -> Vec<u8> {
    let header = Writer::new().byte(version).fixed(&salt);
    [cost.memory, cost.passes, cost.lanes]
        .into_iter()
        .fold(header, |header, value| header.fixed(&value.to_be_bytes()))
        .finish()
}

/// The version, the salt and the cost, and what follows them.
type Header<'a> = (u8, [u8; 16], Cost, &'a [u8]);

fn read_header(locked: &[u8]) -> Result<Header<'_>, FormatError> {
    let mut reader = Reader::new(locked);
    let version = reader.byte()?;
    if version != VERSION && version != CHANGING {
        return Err(FormatError::UnknownVersion(version));
    }
    let salt = reader.fixed()?;
    let cost = Cost {
        memory: u32::from_be_bytes(reader.fixed()?),
        passes: u32::from_be_bytes(reader.fixed()?),
        lanes: u32::from_be_bytes(reader.fixed()?),
    };
    Ok((version, salt, cost, reader.rest()))
}
