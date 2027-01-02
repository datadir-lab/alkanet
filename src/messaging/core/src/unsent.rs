// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What our own devices were not told yet about chats (see `syncing.rs`), kept for each device until it is sealed
//! for it. A device without a session yet, or one for which sealing failed, gets it later. It is saved with the
//! profile.

use crate::client::Client;
use crate::records::Part;
use alkanet_crypto_core::{Identity, Moment, Sessions};
use alkanet_envelope_core::{Between, Body, Event, EventId, FormatError, Reader, Setting, Writer};
use alloc::boxed::Box;
use alloc::vec::Vec;
use core::mem;

/// The most events that wait for one device. The oldest are dropped first.
const MAX_UNSENT: usize = 1_000;
/// After sealing failed, when to try again.
const RETRY_AFTER: u64 = 60_000;

/// Whether `newer` makes `older` useless: the same setting of the same chat.
fn replaces(newer: &Between, older: &Between) -> bool {
    let kind = |setting: &Setting| core::mem::discriminant(setting);
    match (newer, older) {
        (
            Between::Settings { chat, setting, .. },
            Between::Settings {
                chat: old_chat,
                setting: old_setting,
                ..
            },
        ) => chat == old_chat && kind(setting) == kind(old_setting),
        _ => false,
    }
}

impl<S: Sessions> Client<S> {
    /// Keeps an event for every own listed device, until it is sealed for it.
    pub(crate) fn queue_own(&mut self, between: &Between) {
        for device in self.own_listed() {
            let (unsent, waiting) = (&mut self.unsent, |(to, old): &(Identity, Between)| {
                *to != device || !replaces(between, old)
            });
            unsent.retain(waiting);
            unsent.push((device, between.clone()));
            let count = unsent.iter().filter(|(to, _)| *to == device).count();
            if count > MAX_UNSENT
                && let Some(oldest) = unsent.iter().position(|(to, _)| *to == device)
            {
                unsent.remove(oldest);
            }
        }
        self.unsaved.mark(Part::Profile);
    }

    /// Seals what waits for devices that we can reach. The rest waits.
    pub(crate) fn send_unsent(&mut self, moment: &mut Moment<'_>) {
        if self.unsent.is_empty() || moment.now < self.unsent_retry_at {
            return;
        }
        let own = self.own_listed();
        let waiting = mem::take(&mut self.unsent);
        let (mut sent, mut failed) = (false, false);
        for (device, between) in waiting {
            if !own.contains(&device) {
                sent = true;
                continue;
            }
            if self.destination_of(device).is_some() {
                if self.send_between(device, between.clone(), moment).is_ok() {
                    sent = true;
                    continue;
                }
                failed = true;
            }
            self.unsent.push((device, between));
        }
        if failed {
            self.unsent_retry_at = moment.now + RETRY_AFTER;
        }
        if sent {
            self.unsaved.mark(Part::Profile);
        }
    }

    /// When [`Client::send_unsent`] has something to do: only for devices that we can reach.
    pub(crate) fn first_unsent(&self) -> Option<u64> {
        let mut unsent = self.unsent.iter();
        let reachable = unsent.any(|(device, _)| self.destination_of(*device).is_some());
        reachable.then_some(self.unsent_retry_at)
    }
}

/// After the deleted chats in the profile.
pub(crate) fn write_unsent(writer: Writer, unsent: &[(Identity, Between)]) -> Writer {
    let writer = writer.number(unsent.len() as u64);
    unsent.iter().fold(writer, |writer, (device, between)| {
        let event = Event {
            id: EventId([0; 16]),
            at: 0,
            lists: None,
            chain: None,
            body: Body::Between(Box::new(between.clone())),
        };
        // Every queued event was made by this client, and encodes.
        let bytes = event.encode().unwrap_or_default();
        writer.fixed(&device.0).sized(&bytes)
    })
}

pub(crate) fn read_unsent(value: &mut Reader<'_>) -> Result<Vec<(Identity, Between)>, FormatError> {
    if value.is_empty() {
        return Ok(Vec::new());
    }
    let count = value.number()?;
    if count > (MAX_UNSENT * 5) as u64 {
        return Err(FormatError::TooLarge);
    }
    let mut unsent = Vec::new();
    for _ in 0..count {
        let device = Identity(value.fixed()?);
        let Body::Between(between) = Event::decode(value.sized()?)?.body else {
            return Err(FormatError::Invalid);
        };
        unsent.push((device, *between));
    }
    Ok(unsent)
}
