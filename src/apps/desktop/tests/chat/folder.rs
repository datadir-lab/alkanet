// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The folder of an app under test.

use alkanet_crypto_keychain::Keychain;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

/// A folder that is deleted after the test, and the keychain of its computer, which is kept in memory.
pub struct Folder(pub PathBuf, pub Option<Keychain>);

impl Folder {
    pub fn new() -> Arc<Self> {
        Self::with(Some(Keychain::in_memory()))
    }

    pub fn with(keychain: Option<Keychain>) -> Arc<Self> {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let name = format!("alkanet-desktop-{}-{number}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&path);
        Arc::new(Self(path, keychain))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
