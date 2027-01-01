// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Changes the passphrase in the background, so that the window can show how it goes. See ADR-0059.

use crate::Changed;
use crate::running::Running;
use alkanet_crypto_core::CryptoError;
use alkanet_crypto_signal::SystemRandom;
use alkanet_crypto_vault::{Cost, MIN_PASSPHRASE, PassphraseVault};
use alkanet_messaging_disk::ChangeError;
use alkanet_messaging_ui::{Change, Changing, tr};
use std::sync::{Arc, Mutex, PoisonError};
use zeroize::Zeroizing;

/// How the last change goes, shared with the thread that does it.
pub struct Passphrase {
    state: Arc<Mutex<Option<Change>>>,
    changed: Changed,
}

impl Passphrase {
    pub fn new(changed: Changed) -> Self {
        Self {
            state: Arc::default(),
            changed,
        }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, Option<Change>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn explain(error: ChangeError) -> Change {
    Change::Failed(match error {
        ChangeError::Refused(CryptoError::ShortPassphrase) => {
            tr!("passphrase.short", count = MIN_PASSPHRASE)
        }
        ChangeError::Refused(_) => return Change::Wrong,
        ChangeError::Failed(reason) => tr!("change.failed", reason = reason),
        ChangeError::Unfinished(reason) => tr!("change.unfinished", reason = reason),
    })
}

impl Changing for Running {
    fn change_passphrase(&mut self, current: &str, new: &str) {
        let mut state = self.passphrase.state();
        if matches!(*state, Some(Change::Running(..))) {
            return;
        }
        *state = Some(Change::Running(0, 0));
        drop(state);
        let (current, new) = (
            Zeroizing::new(current.to_owned()),
            Zeroizing::new(new.to_owned()),
        );
        let (shared, changed) = (
            Arc::clone(&self.passphrase.state),
            Arc::clone(&self.passphrase.changed),
        );
        let store = self.store.clone();
        let system = self.system.clone();
        std::thread::spawn(move || {
            let report = |change| {
                *shared.lock().unwrap_or_else(PoisonError::into_inner) = Some(change);
                changed();
            };
            let mut slot = None;
            let renew = |locked: &[u8]| {
                let vault = PassphraseVault::unlock(locked, &current)?;
                let renewed = vault.renew(&new, Cost::STANDARD, &mut SystemRandom)?;
                // The new passphrase has a new key, which the old slot does not open. See ADR-0070.
                slot = system.slot_for(&renewed);
                Ok(renewed)
            };
            let mut progress = |done, all| report(Change::Running(done, all));
            let result = store.with(|disk| disk.change(renew, &mut progress));
            if let (Ok(()), Some(slot)) = (&result, slot) {
                system.replace(&slot);
            }
            report(result.map_or_else(explain, |()| Change::Done));
        });
    }

    fn change(&self) -> Option<Change> {
        self.passphrase.state().clone()
    }

    fn forget_change(&mut self) {
        let mut state = self.passphrase.state();
        if !matches!(*state, Some(Change::Running(..))) {
            *state = None;
        }
    }
}
