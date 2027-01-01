// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Keeps one key of 32 bytes in the keychain of the system, and nothing else. See ADR-0070.

mod native;

use keyring_core::{CredentialStore, Entry, Error};
use std::fmt::Write;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use zeroize::Zeroizing;

/// The service of every entry. The account is a random name, so that the entry says nothing about the person.
const SERVICE: &str = "alkanet";

/// A key from the keychain. It is erased when it is dropped.
pub type Key = Zeroizing<[u8; 32]>;

/// Why the keychain did not do it. It has no details, because they could name the entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeychainError {
    /// There is no such entry.
    Missing,
    /// The keychain is locked, or the person or the system refused.
    Refused,
    /// The entry is not a key of ours, or the keychain failed.
    Failed,
}

/// A keychain, the one of this computer or one in memory for tests.
#[derive(Clone)]
pub struct Keychain {
    store: Arc<CredentialStore>,
    /// How often a key was loaded, for the tests of ADR-0049.
    loads: Arc<AtomicUsize>,
}

impl Keychain {
    /// The keychain of this computer: the login keychain on macOS, the Credential Manager on Windows, and the
    /// Secret Service on Linux. `None` if there is none, such as on Linux without GNOME Keyring or `KWallet`.
    #[must_use]
    pub fn of_this_computer() -> Option<Self> {
        native::store().map(Self::new)
    }

    /// A keychain that keeps its keys in memory until it is dropped.
    ///
    /// # Panics
    /// Never: the store in memory cannot fail to start.
    #[must_use]
    pub fn in_memory() -> Self {
        let store: Arc<CredentialStore> =
            keyring_core::mock::Store::new().expect("a store in memory");
        Self::new(store)
    }

    fn new(store: Arc<CredentialStore>) -> Self {
        Self {
            store,
            loads: Arc::default(),
        }
    }

    fn entry(&self, name: &[u8; 16]) -> Result<Entry, KeychainError> {
        Entry::new_in_store(&self.store, SERVICE, &account(name)).map_err(|error| explain(&error))
    }

    /// Stores a key under a name, and replaces what was there.
    ///
    /// # Errors
    /// See [`KeychainError`].
    pub fn store(&self, name: &[u8; 16], key: &[u8; 32]) -> Result<(), KeychainError> {
        self.entry(name)?
            .set_secret(key)
            .map_err(|error| explain(&error))
    }

    /// Loads the key with this name.
    ///
    /// # Errors
    /// See [`KeychainError`].
    pub fn load(&self, name: &[u8; 16]) -> Result<Key, KeychainError> {
        self.loads.fetch_add(1, Ordering::Relaxed);
        let secret = Zeroizing::new(
            self.entry(name)?
                .get_secret()
                .map_err(|error| explain(&error))?,
        );
        let mut key = Key::default();
        if secret.len() != key.len() {
            return Err(KeychainError::Failed);
        }
        key.copy_from_slice(&secret);
        Ok(key)
    }

    /// Deletes the key with this name. A missing key counts as deleted.
    ///
    /// # Errors
    /// See [`KeychainError`].
    pub fn delete(&self, name: &[u8; 16]) -> Result<(), KeychainError> {
        match self
            .entry(name)?
            .delete_credential()
            .map_err(|error| explain(&error))
        {
            Err(KeychainError::Missing) => Ok(()),
            other => other,
        }
    }

    /// How often [`Keychain::load`] was called.
    #[must_use]
    pub fn loads(&self) -> usize {
        self.loads.load(Ordering::Relaxed)
    }
}

/// The name in hexadecimal digits.
fn account(name: &[u8; 16]) -> String {
    name.iter()
        .fold(String::with_capacity(32), |mut account, byte| {
            let _ = write!(account, "{byte:02x}");
            account
        })
}

/// The error without its details. Some of them hold the secret, or name the entry.
fn explain(error: &Error) -> KeychainError {
    match error {
        Error::NoEntry => KeychainError::Missing,
        Error::NoStorageAccess(_) => KeychainError::Refused,
        _ => KeychainError::Failed,
    }
}

#[cfg(test)]
mod tests;
