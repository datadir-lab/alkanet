// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The saved profile, and what is saved with it.

use crate::client::{Client, Profile};
use crate::habits::Habits;
use crate::portraits::Portrait;
use crate::records;
use alkanet_crypto_core::{PublicKey, Sessions};
use alkanet_envelope_core::{FormatError, Reader, Writer};
use alkanet_routes_core::Mode;

/// What belongs to this device and account, apart from the profile.
#[derive(Default)]
pub(crate) struct Device {
    /// Whether it is for a public address.
    is_public: bool,
    habits: Habits,
    portrait: Portrait,
}

impl Device {
    pub(crate) fn put<S: Sessions>(self, client: &mut Client<S>) {
        client.is_public = self.is_public;
        client.habits = self.habits;
        client.portrait = self.portrait;
    }
}

/// The profile, and what is saved with it.
type Saved = (Profile, Mode, Option<PublicKey>, Device);

impl Profile {
    pub(crate) fn write(&self, mode: Mode, account: &PublicKey) -> Writer {
        records::write()
            .byte(records::mode_number(mode))
            .sized(self.name.as_bytes())
            .sized(self.relay.as_bytes())
            .sized(&account.0)
    }

    /// The account is missing if this was saved before there were any. Each later part may be missing too.
    pub(crate) fn read(mut value: Reader<'_>) -> Result<Saved, FormatError> {
        let mode = records::read_mode(&mut value)?;
        let profile = Self {
            name: value.text()?,
            relay: value.text()?,
        };
        if value.is_empty() {
            return Ok((profile, mode, None, Device::default()));
        }
        let account = PublicKey(value.sized()?.to_vec());
        let is_public = !value.is_empty() && value.byte()? == 1;
        let habits = if value.is_empty() { 0 } else { value.byte()? };
        let portrait = Portrait::read(&mut value)?;
        value.end()?;
        let habits = Habits::from_number(habits)?;
        let device = Device {
            is_public,
            habits,
            portrait,
        };
        Ok((profile, mode, Some(account), device))
    }
}
