// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Seals an event for a contact and queues it.

use crate::client::{Client, CommandError, EXPIRES_AFTER};
use crate::records::Part;
use alkanet_crypto_core::{Identity, Moment, Sessions};
use alkanet_envelope_core::{Body, Envelope, Event, EventId};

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
        let lists = self.lists_for(to);
        let contact = self
            .contacts
            .get_mut(&to)
            .ok_or(CommandError::UnknownContact)?;
        contact.check_agreed()?;
        let id = EventId(moment.bytes());
        let event = Event {
            id,
            at: moment.now,
            lists,
            body,
        }
        .encode()?;
        self.unsaved.mark(Part::Session(to));
        let envelope = Envelope {
            to: contact.destination.address,
            expires_at: moment.now + EXPIRES_AFTER,
            sealed: self.sessions.seal(to, &event, moment.again())?,
        };
        let queued = contact.queue_for((to, to), [id, of.unwrap_or(id)], envelope.encode()?);
        let number = queued.ok_or(CommandError::UnknownContact)?;
        self.unsaved.mark(Part::Outgoing(to, number));
        Ok(id)
    }
}
