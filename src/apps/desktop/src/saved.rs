// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Opens the saved chats.

use alkanet_crypto_core::CryptoError;
use alkanet_crypto_signal::{SignalSessions, SystemRandom};
use alkanet_crypto_vault::{Cost, MIN_PASSPHRASE, PassphraseVault};
use alkanet_messaging_core::{Client, Profile};
use alkanet_messaging_disk::{Account, Disk, OpenError, share, split};
use alkanet_messaging_driver::now;
use alkanet_messaging_ui::{Refusal, Start, tr};
use alkanet_routes_core::Mode;
use std::path::Path;

pub type Store = Account<Disk<PassphraseVault>>;

/// What was saved, and where each account continues to save.
pub struct Opened {
    pub private: (Client<SignalSessions>, Store),
    pub public: (Option<Client<SignalSessions>>, Store),
}

/// Unlocks the chats in a folder. If there are none, it creates a new identity there.
pub fn open(folder: &Path, start: &Start<'_>) -> Result<Opened, Refusal> {
    let (disk, saved) = Disk::open(folder, Box::new(SystemRandom), |locked| match locked {
        Some(locked) => PassphraseVault::unlock(locked, start.passphrase),
        None => PassphraseVault::create(start.passphrase, Cost::STANDARD, &mut SystemRandom),
    })
    .map_err(|error| explain(&error))?;
    let restore = |saved| {
        let restored = Client::restore(saved, now(&mut SystemRandom));
        restored.map_err(|_| explain(&OpenError::Damaged))
    };
    let (of_private, of_public) = split(saved);
    let (private, public) = (restore(&of_private)?, restore(&of_public)?);
    if private.is_none() && public.is_some() {
        return Err(explain(&OpenError::Damaged));
    }
    let new = || {
        create(Profile {
            name: start.name.to_owned(),
            relay: start.relay.to_owned(),
        })
    };
    let (private_store, public_store) = share(disk);
    Ok(Opened {
        private: (private.unwrap_or_else(new), private_store),
        public: (public, public_store),
    })
}

/// A client with a new identity.
pub fn create(profile: Profile) -> Client<SignalSessions> {
    let mode = Mode::for_relay(&profile.relay);
    let sessions = SignalSessions::new(&mut SystemRandom);
    Client::new(sessions, profile, mode, now(&mut SystemRandom))
}

fn explain(error: &OpenError) -> Refusal {
    Refusal::Other(match error {
        OpenError::Locked(CryptoError::ShortPassphrase) => {
            return Refusal::Passphrase(tr!("passphrase.short", count = MIN_PASSPHRASE));
        }
        OpenError::Locked(_) => return Refusal::Passphrase(tr!("open.wrong").to_owned()),
        OpenError::InUse => tr!("open.in-use").to_owned(),
        OpenError::Damaged => tr!("open.damaged").to_owned(),
        OpenError::Failed(reason) => tr!("open.failed", reason = reason),
    })
}
