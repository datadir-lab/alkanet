// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Opens the saved chats.

use alkanet_crypto_core::CryptoError;
use alkanet_crypto_signal::{SignalSessions, SystemRandom};
use alkanet_crypto_vault::{Cost, PassphraseVault};
use alkanet_messaging_core::{Client, Profile};
use alkanet_messaging_disk::{Disk, OpenError};
use alkanet_messaging_driver::now;
use alkanet_messaging_ui::Start;
use alkanet_routes_core::Mode;
use std::path::Path;

type Opened = (Disk<PassphraseVault>, Client<SignalSessions>);

/// Unlocks the chats in a folder. If there are none, it creates a new identity there.
pub fn open(folder: &Path, start: &Start<'_>) -> Result<Opened, String> {
    let (disk, saved) = Disk::open(folder, Box::new(SystemRandom), |locked| match locked {
        Some(locked) => PassphraseVault::unlock(locked, start.passphrase),
        None => PassphraseVault::create(start.passphrase, Cost::STANDARD, &mut SystemRandom),
    })
    .map_err(|error| explain(&error))?;
    let restored = Client::restore(&saved, now(&mut SystemRandom))
        .map_err(|_| explain(&OpenError::Damaged))?;
    let new = || {
        let profile = Profile {
            name: start.name.to_owned(),
            relay: start.relay.to_owned(),
        };
        let mode = Mode::for_relay(&profile.relay);
        let sessions = SignalSessions::new(&mut SystemRandom);
        Client::new(sessions, profile, mode, now(&mut SystemRandom))
    };
    Ok((disk, restored.unwrap_or_else(new)))
}

fn explain(error: &OpenError) -> String {
    match error {
        OpenError::InUse => "Your chats are already open in another window.".to_owned(),
        OpenError::Locked(CryptoError::ShortPassphrase) => {
            "The passphrase needs at least 12 characters. Several words are easy to remember."
                .to_owned()
        }
        OpenError::Locked(_) => "This passphrase does not open your chats.".to_owned(),
        OpenError::Damaged => {
            "The saved chats are damaged or incomplete. Nothing was changed.".to_owned()
        }
        OpenError::Failed(reason) => format!("The saved chats cannot be opened. ({reason})"),
    }
}
