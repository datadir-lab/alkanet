// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The saved profile, and what is saved with it.

use crate::client::Client;
use crate::habits::Habits;
use crate::portraits::Portrait;
use crate::records;
use crate::syncing::Marker;
use crate::unsent::read_unsent;
use alkanet_crypto_core::{Identity, PublicKey, Sessions};
use alkanet_envelope_core::Between;
use alkanet_envelope_core::{FormatError, Reader, Writer};
use alkanet_routes_core::Mode;
use alloc::string::String;
use alloc::vec::Vec;

/// Who we are on this device.
#[derive(Clone, Debug)]
pub struct Profile {
    /// Told only to people for whom we chose that, see [`crate::Names`].
    pub name: String,
    /// The relay where we receive, with its key, see `alkanet_routes_core::address`.
    pub relay: String,
}

/// What belongs to this device and account, apart from the profile.
#[derive(Default)]
pub(crate) struct Device {
    /// Whether it is for a public address.
    is_public: bool,
    habits: Habits,
    portrait: Portrait,
    deleted: Vec<Marker>,
    unsent: Vec<(Identity, Between)>,
}

impl Device {
    pub(crate) fn put<S: Sessions>(self, client: &mut Client<S>) {
        client.is_public = self.is_public;
        client.habits = self.habits;
        client.portrait = self.portrait;
        client.deleted = self.deleted;
        client.unsent = self.unsent;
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
        let deleted = read_markers(&mut value)?;
        let unsent = read_unsent(&mut value)?;
        value.end()?;
        let habits = Habits::from_number(habits)?;
        let device = Device {
            is_public,
            habits,
            portrait,
            deleted,
            unsent,
        };
        Ok((profile, mode, Some(account), device))
    }
}

/// The most chats that we remember to have deleted.
const MAX_MARKERS: u64 = 10_000;

/// Chats that we deleted, after the rest of the profile.
pub(crate) fn write_markers(writer: Writer, markers: &[Marker]) -> Writer {
    let writer = writer.number(markers.len() as u64);
    markers.iter().fold(writer, |writer, marker| {
        let at = marker.at.unwrap_or(u64::MAX);
        writer.fixed(&marker.chat.0).number(at)
    })
}

fn read_markers(value: &mut Reader<'_>) -> Result<Vec<Marker>, FormatError> {
    if value.is_empty() {
        return Ok(Vec::new());
    }
    let count = value.number()?;
    if count > MAX_MARKERS {
        return Err(FormatError::TooLarge);
    }
    let marker = |value: &mut Reader<'_>| {
        let chat = Identity(value.fixed()?);
        let at = value.number()?;
        Ok(Marker {
            chat,
            at: (at != u64::MAX).then_some(at),
        })
    };
    (0..count).map(|_| marker(value)).collect()
}
