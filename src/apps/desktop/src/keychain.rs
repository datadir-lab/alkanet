// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The keychain of this computer opens the chats when the app starts, and only then. See ADR-0070 and ADR-0049.
//!
//! The slot file holds the random name of the keychain entry, and the passphrase key sealed with the key in that
//! entry. Without the file, the entry opens nothing.

use crate::running::Running;
use alkanet_crypto_core::Random;
use alkanet_crypto_keychain::{Key, Keychain};
use alkanet_crypto_signal::SystemRandom;
use alkanet_crypto_vault::PassphraseVault;
use alkanet_messaging_disk::{read_keys, read_system, remove_system, replace_system};
use alkanet_messaging_ui::{Refusal, SystemUnlock, Unlocking, tr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

/// The name of a keychain entry.
type Name = [u8; 16];

/// The keychain, and the folder whose slot it opens.
#[derive(Clone)]
pub struct System {
    folder: PathBuf,
    keychain: Option<Keychain>,
    /// Whether the keychain opens the chats, as far as this copy knows.
    state: SystemUnlock,
    /// The key that opened no slot when the app started. The passphrase writes the slot again with it.
    repair: Arc<Mutex<Option<(Name, Key)>>>,
}

/// The name of the entry, and the slot.
fn split(file: &[u8]) -> Option<(Name, &[u8])> {
    let (name, slot) = file.split_first_chunk::<16>()?;
    Some((*name, slot))
}

impl System {
    pub fn new(folder: PathBuf, keychain: Option<Keychain>) -> Self {
        Self {
            folder,
            keychain,
            state: SystemUnlock::Unavailable,
            repair: Arc::default(),
        }
    }

    /// A copy that knows whether the keychain opens the chats now.
    pub fn refreshed(&self) -> Self {
        let mut system = self.clone();
        system.state = system.read_state();
        system
    }

    fn read_state(&self) -> SystemUnlock {
        match (&self.keychain, read_system(&self.folder)) {
            (None, _) => SystemUnlock::Unavailable,
            (Some(_), Ok(Some(_))) => SystemUnlock::On,
            (Some(_), _) => SystemUnlock::Off,
        }
    }

    /// The key and the slot, if there is a slot. Only for the start of the app.
    ///
    /// # Errors
    /// The note for the first screen, if the keychain or the slot failed.
    pub fn at_start(&self) -> Option<Result<(Key, Vec<u8>), String>> {
        let file = read_system(&self.folder).ok()??;
        let failed = || tr!("keychain.failed").to_owned();
        let Some(keychain) = &self.keychain else {
            return Some(Err(failed()));
        };
        let Some((name, slot)) = split(&file) else {
            return Some(Err(failed()));
        };
        let Ok(key) = keychain.load(&name) else {
            return Some(Err(failed()));
        };
        *self.lock_repair() = Some((name, key.clone()));
        Some(Ok((key, slot.to_vec())))
    }

    /// The key opened the chats, so nothing needs to be written again.
    pub fn opened(&self) {
        self.lock_repair().take();
    }

    /// After the passphrase opened the vault: writes the slot again if the keychain opened none at the start.
    pub fn repair(&self, vault: &PassphraseVault) {
        if let Some((name, key)) = self.lock_repair().take()
            && let Ok(slot) = vault.system_slot(&key, &mut SystemRandom)
        {
            // If this fails, the next start asks for the passphrase again.
            let _ = replace_system(&self.folder, &[name.as_slice(), &slot].concat());
        }
    }

    /// A slot for a vault with a new passphrase, if the keychain opens the chats. See ADR-0059.
    pub fn slot_for(&self, vault: &PassphraseVault) -> Option<Vec<u8>> {
        let file = read_system(&self.folder).ok()??;
        let (name, _) = split(&file)?;
        let key = self.keychain.as_ref()?.load(&name).ok()?;
        let slot = vault.system_slot(&key, &mut SystemRandom).ok()?;
        Some([name.as_slice(), &slot].concat())
    }

    /// Replaces the slot after the passphrase changed. If this fails, the next start asks for the passphrase, which
    /// writes it again.
    pub fn replace(&self, file: &[u8]) {
        let _ = replace_system(&self.folder, file);
    }

    fn lock_repair(&self) -> std::sync::MutexGuard<'_, Option<(Name, Key)>> {
        self.repair.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn turn_on(&self, passphrase: &str) -> Result<(), Refusal> {
        let other = |text: String| Refusal::Other(text);
        let keychain =
            (self.keychain.as_ref()).ok_or_else(|| other(tr!("keychain.missing").to_owned()))?;
        let not_saved = |error: std::io::Error| other(tr!("keychain.not-saved", reason = error));
        let locked = read_keys(&self.folder).map_err(not_saved)?;
        let locked = locked.ok_or_else(|| Refusal::Passphrase(tr!("open.wrong").to_owned()))?;
        let vault = PassphraseVault::unlock(&locked, passphrase)
            .map_err(|_| Refusal::Passphrase(tr!("open.wrong").to_owned()))?;
        let (mut name, mut key) = (Name::default(), Key::default());
        SystemRandom.fill(&mut name);
        SystemRandom.fill(&mut *key);
        let refused = || other(tr!("keychain.refused").to_owned());
        let slot = (vault.system_slot(&key, &mut SystemRandom)).map_err(|_| refused())?;
        let old = read_system(&self.folder).ok().flatten();
        keychain.store(&name, &key).map_err(|_| refused())?;
        if let Err(error) = replace_system(&self.folder, &[name.as_slice(), &slot].concat()) {
            let _ = keychain.delete(&name);
            return Err(not_saved(error));
        }
        // An entry from an earlier slot opens nothing any more.
        if let Some((old, _)) = old.as_deref().and_then(split) {
            let _ = keychain.delete(&old);
        }
        Ok(())
    }

    fn turn_off(&self) -> Result<(), String> {
        let not_saved = |error: std::io::Error| tr!("keychain.not-saved", reason = error);
        let file = read_system(&self.folder).map_err(not_saved)?;
        // First the slot, because the entry alone opens nothing.
        remove_system(&self.folder).map_err(not_saved)?;
        let entry = file.as_deref().and_then(split).map(|(name, _)| name);
        match (entry, &self.keychain) {
            (Some(name), Some(keychain)) if keychain.delete(&name).is_err() => {
                Err(tr!("keychain.not-deleted").to_owned())
            }
            _ => Ok(()),
        }
    }
}

impl Unlocking for Running {
    fn system_unlock(&self) -> SystemUnlock {
        self.system.state
    }

    fn turn_on_system_unlock(&mut self, passphrase: &str) -> Result<(), Refusal> {
        let result = self.system.turn_on(passphrase);
        self.system.state = self.system.read_state();
        result
    }

    fn turn_off_system_unlock(&mut self) -> Result<(), String> {
        let result = self.system.turn_off();
        self.system.state = self.system.read_state();
        result
    }
}
