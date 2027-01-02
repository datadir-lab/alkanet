// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Updates: a text or a picture for chosen contacts, which stays one day. Each of them gets a copy of their own,
//! in their chat, and nothing in it says who else got one. See ADR-0066.

use crate::attachments::Attachment;
use crate::client::{Client, CommandError};
use crate::contact::{Message, State};
use crate::devices::Lane;
use crate::noted::Notes;
use crate::records::Part;
use crate::who::Standing;
use alkanet_crypto_core::{Identity, Moment, Sessions};
use alkanet_envelope_core::{Body, Event, EventId, MAX_PIECE, MAX_TEXT, Media};
use alloc::boxed::Box;
use alloc::string::{String, ToString};
use alloc::sync::Arc;
use alloc::vec::Vec;

/// The most people who get our updates. A picture is up to 16 envelopes for each of them.
pub const MAX_CHOSEN: usize = 100;
/// How long an update stays, in milliseconds. A chat's timer does not change it.
pub const UPDATE_LIFE: u64 = 24 * 3_600_000;
/// Each copy waits at least this long, in milliseconds, so that a relay sees no burst into many mailboxes.
const PAUSE: u64 = 60_000;
/// And up to this much longer, by chance.
const LUCK: u64 = 240_000;

/// What an update holds.
#[derive(Clone, Copy)]
pub(crate) enum Shared<'a> {
    Text(&'a str),
    Picture(&'a [u8]),
}

/// The events of one copy: its text, or the pieces of its picture, each with an ID of its own.
fn parts_of(
    copy: EventId,
    text: &str,
    pieces: &[Arc<[u8]>],
    moment: &mut Moment<'_>,
) -> Result<Vec<(EventId, Body)>, CommandError> {
    let parts = u8::try_from(pieces.len()).map_err(|_| CommandError::TooLong)?;
    if pieces.is_empty() {
        return Ok([(copy, Body::Text(text.to_string()))].to_vec());
    }
    let mut bodies = Vec::new();
    for (part, bytes) in (0..).zip(pieces) {
        let body = Body::Piece {
            media: Media::Picture,
            of: copy,
            part,
            parts,
            bytes: bytes.to_vec(),
        };
        bodies.push((EventId(moment.bytes()), body));
    }
    Ok(bodies)
}

impl<S: Sessions> Client<S> {
    /// Chooses whether a contact gets our updates from now on. Nobody is told, and updates they have stay.
    ///
    /// # Errors
    /// If there is no such contact, we or they have not accepted the other, the account is blocked, or more than
    /// [`MAX_CHOSEN`] would be chosen.
    pub fn choose(&mut self, with: Identity, chosen: bool) -> Result<(), CommandError> {
        if chosen {
            self.check_open(with)?;
            let contact = self.contacts.get(&with);
            contact
                .ok_or(CommandError::UnknownContact)?
                .check_agreed()?;
            if self.chosen().len() >= MAX_CHOSEN && !self.contacts[&with].updates.chosen {
                return Err(CommandError::TooMany);
            }
        }
        let contact = self.contacts.get_mut(&with);
        contact.ok_or(CommandError::UnknownContact)?.updates.chosen = chosen;
        self.unsaved.mark(Part::Contact(with));
        Ok(())
    }

    /// Who gets our updates now. Nobody at first. A chosen contact whose account is blocked, or who has not accepted
    /// us any more, gets nothing and is not counted; the choice comes back if that changes.
    #[must_use]
    pub fn chosen(&self) -> Vec<Identity> {
        let can_get = |(with, contact): &(&Identity, &crate::contact::Contact)| {
            contact.updates.chosen
                && contact.check_agreed().is_ok()
                && self.check_open(**with).is_ok()
        };
        self.contacts
            .iter()
            .filter(can_get)
            .map(|(with, _)| *with)
            .collect()
    }

    /// Chooses whether updates from a contact are shown and kept. They are not told.
    ///
    /// # Errors
    /// If there is no such contact.
    pub fn hide_updates(&mut self, with: Identity, hidden: bool) -> Result<(), CommandError> {
        let contact = self.contacts.get_mut(&with);
        contact.ok_or(CommandError::UnknownContact)?.updates.hidden = hidden;
        self.unsaved.mark(Part::Contact(with));
        Ok(())
    }

    /// Sends a text to everyone chosen. Returns the update, which [`Client::take_back_update`] knows.
    ///
    /// # Errors
    /// If nobody is chosen, the text is empty or too long, or for the reasons of [`Client::write`].
    pub fn post(&mut self, text: &str, moment: Moment<'_>) -> Result<EventId, CommandError> {
        if text.is_empty() {
            return Err(CommandError::NotPossible);
        }
        if text.len() > MAX_TEXT {
            return Err(CommandError::TooLong);
        }
        self.spread(Shared::Text(text), moment)
    }

    /// Sends a picture to everyone chosen. It must not say anything about its origin any more.
    ///
    /// # Errors
    /// If nobody is chosen, it is empty or too large, or for the reasons of [`Client::write`].
    pub fn post_picture(
        &mut self,
        bytes: &[u8],
        moment: Moment<'_>,
    ) -> Result<EventId, CommandError> {
        Attachment::whole(Media::Picture, bytes).ok_or(CommandError::TooLong)?;
        self.spread(Shared::Picture(bytes), moment)
    }

    fn spread(
        &mut self,
        what: Shared<'_>,
        mut moment: Moment<'_>,
    ) -> Result<EventId, CommandError> {
        let open = self.chosen();
        if open.is_empty() {
            return Err(CommandError::NobodyChosen);
        }
        let update = EventId(moment.bytes());
        for to in open {
            self.send_copy(to, update, what, &mut moment)?;
        }
        Ok(update)
    }

    /// One copy, with IDs of its own, that leaves after its own random wait.
    fn send_copy(
        &mut self,
        to: Identity,
        update: EventId,
        what: Shared<'_>,
        moment: &mut Moment<'_>,
    ) -> Result<(), CommandError> {
        let copy = EventId(moment.bytes());
        let after = self.wait(moment);
        let (text, pieces): (String, Vec<Arc<[u8]>>) = match what {
            Shared::Text(text) => (text.to_string(), Vec::new()),
            Shared::Picture(bytes) => (
                String::new(),
                bytes.chunks(MAX_PIECE).map(Arc::from).collect(),
            ),
        };
        let bodies = parts_of(copy, &text, &pieces, moment)?;
        for (id, body) in bodies {
            let event = Event {
                id,
                at: moment.now,
                lists: self.lists_for(to),
                chain: None,
                body: Body::Update(Box::new(body)),
            };
            self.queue_copy(to, (event, copy), after, moment)?;
        }
        let attachment = match what {
            Shared::Text(_) => None,
            Shared::Picture(bytes) => Attachment::whole(Media::Picture, bytes),
        };
        let notes = Notes {
            ends_at: moment.now + UPDATE_LIFE,
            update: Some(update),
            ..Notes::default()
        };
        let message = Message {
            id: copy,
            at: moment.now,
            text,
            attachment,
            notes,
            state: State::Waiting,
        };
        let position = self.append(to, message)?;
        for (part, bytes) in (0..).zip(pieces) {
            self.unsaved.keep(Part::Piece(to, position, part), bytes);
        }
        Ok(())
    }

    /// When a copy may leave: 1 to 5 minutes from now, independently for each one.
    #[allow(
        clippy::unused_self,
        reason = "it belongs with the other steps of sending a copy"
    )]
    fn wait(&self, moment: &mut Moment<'_>) -> u64 {
        let luck = u64::from(u32::from_be_bytes(moment.bytes()));
        moment.now + PAUSE + luck * LUCK / u64::from(u32::MAX)
    }

    fn queue_copy(
        &mut self,
        to: Identity,
        (event, of): (Event, EventId),
        after: u64,
        moment: &mut Moment<'_>,
    ) -> Result<(), CommandError> {
        let contact = self.contacts.get(&to).ok_or(CommandError::UnknownContact)?;
        contact.check_agreed()?;
        // Every device of this contact gets the same copy, after the same wait.
        let devices = crate::sending::recipients(to, contact, moment.now);
        let id = event.id;
        let encoded = self.numbered(Some(to), event)?;
        for device in devices {
            self.seal_held(device, &encoded, ([id, of], after), moment)?;
        }
        Ok(())
    }

    /// Takes an update back from everyone who got it, and deletes it here. Copies not sent yet are not sent.
    ///
    /// # Errors
    /// If there is no such update of ours.
    pub fn take_back_update(
        &mut self,
        update: EventId,
        mut moment: Moment<'_>,
    ) -> Result<(), CommandError> {
        let copies = self.copies(update);
        if copies.is_empty() {
            return Err(CommandError::NotPossible);
        }
        for (with, copy, was_sent) in copies {
            let is_open = self.contacts[&with].standing(with) != Standing::Blocked;
            if was_sent && is_open {
                let id = EventId(moment.bytes());
                let what = alkanet_envelope_core::About::TakenBack;
                let event = Event {
                    id,
                    at: moment.now,
                    lists: self.lists_for(with),
                    chain: None,
                    body: Body::About { of: copy, what },
                };
                let after = self.wait(&mut moment);
                self.queue_copy(with, (event, id), after, &mut moment)?;
            }
            self.delete_message(with, copy)?;
        }
        Ok(())
    }

    /// Our copies of an update that are still there, and whether any part of each left this device.
    fn copies(&self, update: EventId) -> Vec<(Identity, EventId, bool)> {
        let mut copies = Vec::new();
        for (with, contact) in &self.contacts {
            let ours = contact.messages.iter().filter(|message| message.is_ours());
            for message in ours.filter(|message| message.notes.update == Some(update)) {
                let parts = message
                    .attachment
                    .as_ref()
                    .map_or(1, |picture| usize::from(picture.parts()));
                // Sent if any part left for any device.
                let waiting = |lane: Lane<'_>| {
                    let all = lane.outbox.iter();
                    all.filter(|(sealed, _)| sealed.of == message.id).count()
                };
                let lanes = contact
                    .lanes(*with)
                    .filter(|lane| lane.destination.is_some());
                let left = lanes.map(waiting).any(|count| count < parts);
                let was_sent = message.state != State::Waiting || left;
                copies.push((*with, message.id, was_sent));
            }
        }
        copies
    }
}
