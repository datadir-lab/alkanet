// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Sealing events, and queueing them for a contact.

use crate::client::{Client, CommandError};
use crate::records::Part;
use alkanet_crypto_core::{Identity, Moment, Sessions};
use alkanet_envelope_core::{Body, Envelope, Event, EventId};
use alloc::vec::Vec;

/// How long relays may keep our messages, in milliseconds.
const EXPIRES_AFTER: u64 = 14 * 24 * 3_600_000;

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
        let id = EventId(moment.bytes());
        let event = Event {
            id,
            at: moment.now,
            lists: self.lists_for(to),
            body,
        };
        let envelope = self.seal(to, &event, moment)?;
        let contact = self.contacts.get_mut(&to);
        let number = contact.ok_or(CommandError::UnknownContact)?;
        let number = number.queue([id, of.unwrap_or(id)], envelope);
        self.unsaved.mark(Part::Outgoing(to, number));
        Ok(id)
    }

    /// An envelope for a contact who agreed, ready to be queued.
    pub(crate) fn seal(
        &mut self,
        to: Identity,
        event: &Event,
        moment: &mut Moment<'_>,
    ) -> Result<Vec<u8>, CommandError> {
        let contact = self.contacts.get(&to);
        let contact = contact.ok_or(CommandError::UnknownContact)?;
        contact.check_agreed()?;
        let event = event.encode()?;
        self.unsaved.mark(Part::Session(to));
        let envelope = Envelope {
            to: contact.destination.address,
            expires_at: moment.now + EXPIRES_AFTER,
            sealed: self.sessions.seal(to, &event, moment.again())?,
        };
        Ok(envelope.encode()?)
    }
}
