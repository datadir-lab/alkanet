// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Opens saved chats.

use crate::phrase::Guard;
use alkanet_crypto_core::Vault;
use alkanet_crypto_signal::{SignalSessions, SystemRandom};
use alkanet_crypto_vault::{Cost, PassphraseVault};
use alkanet_messaging_core::{Client, Profile, Store};
use alkanet_messaging_disk::{Disk, OpenError};
use alkanet_messaging_driver::{Nowhere, now};
use alkanet_routes_core::Mode;
use std::io::{self, BufRead};
use std::path::Path;

/// What was opened. `guard` is there only with a folder; `is_new` says whether the account was made now.
pub struct Opened {
    pub store: Box<dyn Store + Send>,
    pub client: Client<SignalSessions>,
    pub guard: Option<Guard>,
    pub is_new: bool,
}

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
        return Ok(Opened {
            store: Box::new(Nowhere::default()),
            client: new(),
            guard: None,
            is_new: true,
        });
    };
    println!("passphrase, at least 12 characters (it stays visible here):");
    let passphrase = io::stdin().lock().lines().next();
    let passphrase = passphrase.and_then(Result::ok).unwrap_or_default();
    let mut guard = Guard(Vec::new());
    let (disk, saved) = Disk::open(folder, Box::new(SystemRandom), |locked| {
        let vault = match locked {
            Some(locked) => PassphraseVault::unlock(locked, &passphrase),
            None => PassphraseVault::create(&passphrase, Cost::STANDARD, &mut SystemRandom),
        }?;
        guard = Guard(vault.lock(&mut SystemRandom)?);
        Ok(vault)
    })?;
    let restored =
        Client::restore(&saved, now(&mut SystemRandom)).map_err(|_| OpenError::Damaged)?;
    let is_new = restored.is_none();
    Ok(Opened {
        store: Box::new(disk),
        client: restored.unwrap_or_else(new),
        guard: Some(guard),
        is_new,
    })
}
