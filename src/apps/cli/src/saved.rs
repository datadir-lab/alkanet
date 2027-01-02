// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Opens saved chats.

use alkanet_crypto_signal::{SignalSessions, SystemRandom};
use alkanet_crypto_vault::{Cost, PassphraseVault};
use alkanet_messaging_core::{Client, Profile, Store};
use alkanet_messaging_disk::{Disk, OpenError};
use alkanet_messaging_driver::{Nowhere, now};
use alkanet_routes_core::Mode;
use std::io::{self, BufRead};
use std::path::Path;

type Opened = (Box<dyn Store + Send>, Client<SignalSessions>);

/// A client with a new identity.
pub fn new(profile: Profile) -> Client<SignalSessions> {
    let mode = Mode::for_relay(&profile.relay);
    let sessions = SignalSessions::new(&mut SystemRandom);
    Client::new(sessions, profile, mode, now(&mut SystemRandom))
}

/// Opens the chats in a folder, or creates them with `fresh`. Without a folder, nothing is saved.
pub fn open(folder: Option<&Path>, fresh: Client<SignalSessions>) -> Result<Opened, OpenError> {
    let new = || fresh;
    let Some(folder) = folder else {
        return Ok((Box::new(Nowhere::default()), new()));
    };
    println!("passphrase, at least 12 characters (it stays visible here):");
    let passphrase = io::stdin().lock().lines().next();
    let passphrase = passphrase.and_then(Result::ok).unwrap_or_default();
    let (disk, saved) = Disk::open(folder, Box::new(SystemRandom), |locked| match locked {
        Some(locked) => PassphraseVault::unlock(locked, &passphrase),
        None => PassphraseVault::create(&passphrase, Cost::STANDARD, &mut SystemRandom),
    })?;
    let restored =
        Client::restore(&saved, now(&mut SystemRandom)).map_err(|_| OpenError::Damaged)?;
    Ok((Box::new(disk), restored.unwrap_or_else(new)))
}
