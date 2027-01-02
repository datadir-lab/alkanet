// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Seals an event for each device of a contact, and a copy for each of our own other devices.

use crate::client::{Client, CommandError};
use crate::contact::Contact;
use crate::who::Who;
use alkanet_crypto_core::{Identity, Moment, Sessions};
use alkanet_envelope_core::{Body, Event, EventId};
use alloc::vec::Vec;

impl<S: Sessions> Client<S> {
    pub(crate) fn send(
        &mut self,
        to: Identity,
        body: Body,
        moment: &mut Moment<'_>,
    ) -> Result<EventId, CommandError> {
        self.send_part(to, None, body, moment)
    }

    /// Sends an event that belongs to the message `of`, or stands for itself.
    pub(crate) fn send_part(
        &mut self,
        to: Identity,
        of: Option<EventId>,
        body: Body,
        moment: &mut Moment<'_>,
    ) -> Result<EventId, CommandError> {
        self.check_listed()?;
        let lists = self.lists_for(to);
        let contact = self.contacts.get(&to).ok_or(CommandError::UnknownContact)?;
        contact.check_agreed()?;
        let recipients = recipients(to, contact, moment.now);
        if recipients.is_empty() {
            return Err(CommandError::Unconfirmed);
        }
        let id = EventId(moment.bytes());
        let copy = self.own_copy(to, &body);
        let event = Event {
            id,
            at: moment.now,
            lists,
            chain: None,
            body,
        };
        // One copy for each device of the reader, all with the same ID, so that each shows it once.
        let (encoded, ids) = (
            self.numbered(Some(to), event.clone())?,
            [id, of.unwrap_or(id)],
        );
        for device in recipients {
            self.seal_for(device, &encoded, ids, moment)?;
        }
        if let Some(body) = copy {
            let lists = Some(self.own_lists());
            let copy = self.numbered(
                None,
                Event {
                    body,
                    lists,
                    chain: None,
                    ..event
                },
            )?;
            for device in self.own_listed() {
                // A device that has no session with us yet learns it when it has one.
                let _ = self.seal_for(device, &copy, ids, moment);
            }
        }
        Ok(id)
    }
}

/// The devices of a contact that get an event: each listed one that we can reach. After 35 days without a new
/// list, only the main device (`Account::devices`).
fn recipients(chat: Identity, contact: &Contact, now: u64) -> Vec<Identity> {
    let listed = match &contact.who {
        Who::Known(account) => Some(account.devices(now)),
        _ => None,
    };
    let counts = |device: &Identity| {
        listed.as_ref().map_or(*device == chat, |listed| {
            listed.contains(device) || (*device == chat && listed.is_empty())
        })
    };
    let lanes = contact
        .lanes(chat)
        .filter(|lane| lane.destination.is_some());
    lanes.map(|lane| lane.device).filter(counts).collect()
}
