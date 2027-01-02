// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Copies of what we sent on another own device (spec about several devices, section 5). They show here once, as
//! ours. Nobody else learns of them: no receipt goes to the contact, which would tell that this device exists.

use crate::attachments::{Attachment, Piece};
use crate::client::Client;
use crate::contact::{Message, State};
use crate::forwarding::Origin;
use crate::noted::Notes;
use crate::records::Part;
use crate::unpacking::unwrap;
use alkanet_crypto_core::{Identity, Sessions};
use alkanet_envelope_core::{About, Body, EventId, Life};
use alloc::string::String;

/// Whether what one of our devices said at `at`, in `event`, replaces what is there. Every device decides the same:
/// the later time, and of two with the same time the higher event.
pub(crate) fn is_newer((at, event): (u64, EventId), (old_at, old): (u64, [u8; 16])) -> bool {
    (at, event.0) > (old_at, old)
}

/// When the copy of a disappearing message ends here, or 0. Its life counts from when it was written or from now,
/// whichever is earlier, so that a device that was away shows nothing that ended, and a wrong clock on the other
/// device cannot make it stay longer.
pub(crate) fn end_of_copy(life: Option<Life>, at: u64, now: u64) -> u64 {
    life.map_or(0, |life| at.min(now).saturating_add(life.milliseconds()))
}

impl<S: Sessions> Client<S> {
    /// What we wrote or said on another device.
    pub(crate) fn copied(
        &mut self,
        chat: Identity,
        (id, at): (EventId, u64),
        body: Body,
        now: u64,
    ) {
        let Some(contact) = self.contacts.get_mut(&chat) else {
            return;
        };
        if !contact.seen.insert(id) {
            return;
        }
        let (wraps, body) = unwrap(body);
        let ends_at = end_of_copy(wraps.life, at, now);
        if ends_at != 0 && ends_at <= now {
            // It ended while this device was away.
            return;
        }
        let origin = if wraps.is_forwarded {
            Origin::Forwarded
        } else {
            Origin::Written
        };
        let notes = Notes {
            ends_at,
            is_once: wraps.is_once,
            origin,
            ..Notes::default()
        };
        match Piece::read(body, at) {
            Ok(piece) => self.own_piece(chat, piece, notes),
            Err(Body::Text(text)) => self.own_message(chat, (id, at), text, notes),
            Err(Body::About {
                of,
                what: About::Reply(text),
            }) => {
                let answers = Some(of);
                self.own_message(chat, (id, at), text, Notes { answers, ..notes });
            }
            Err(Body::About { of, what }) => self.own_note(chat, of, ((id, at), what), now),
            Err(Body::Timer(life)) => self.own_wish(chat, life, (id, at)),
            Err(_) => {}
        }
    }

    fn own_message(
        &mut self,
        chat: Identity,
        (id, at): (EventId, u64),
        text: String,
        notes: Notes,
    ) {
        let Some(contact) = self.contacts.get(&chat) else {
            return;
        };
        // A repeat after a restart, when the events seen are forgotten.
        if contact.messages.iter().any(|message| message.id == id) {
            return;
        }
        let message = Message {
            id,
            at,
            text,
            attachment: None,
            notes,
            state: State::Sent,
        };
        if self.append(chat, message).is_ok() {
            self.noted_early(chat, id);
        }
    }

    /// A piece of a picture or a recording. Of what opens once, only the placeholder stays, without bytes, as on the
    /// device that sent it (ADR-0046).
    fn own_piece(&mut self, chat: Identity, piece: Piece, notes: Notes) {
        let Some(contact) = self.contacts.get(&chat) else {
            return;
        };
        let found = contact
            .messages
            .iter()
            .position(|message| message.id == piece.of);
        let position = if let Some(position) = found {
            position as u64
        } else {
            let message = Message {
                id: piece.of,
                at: piece.at,
                text: String::new(),
                attachment: Some(Attachment::new(piece.media, piece.parts)),
                notes,
                state: State::Sent,
            };
            let Ok(position) = self.append(chat, message) else {
                return;
            };
            position
        };
        let of = piece.of;
        self.keep_own_piece(chat, position, piece);
        if found.is_none() {
            self.noted_early(chat, of);
        }
    }

    fn keep_own_piece(&mut self, chat: Identity, position: u64, piece: Piece) {
        let contact = self.contacts.get_mut(&chat);
        let messages = contact.map(|contact| &mut contact.messages);
        let index = usize::try_from(position).ok();
        let message = messages.and_then(|messages| messages.get_mut(index?));
        let Some(message) = message.filter(|message| message.is_ours() && !message.notes.is_once)
        else {
            return;
        };
        let fits = |attachment: &&mut Attachment| {
            attachment.media() == piece.media
                && attachment.parts() == piece.parts
                && !attachment.has(piece.part)
        };
        let Some(attachment) = message.attachment.as_mut().filter(fits) else {
            return;
        };
        if attachment.add(piece.part).is_ok() {
            self.unsaved.mark(Part::Message(chat, position));
            let part = Part::Piece(chat, position, piece.part);
            self.unsaved.keep(part, piece.bytes.into());
        }
    }

    /// Our timer, from another own device. A late one does not replace a newer one.
    fn own_wish(&mut self, chat: Identity, life: Option<Life>, (id, at): (EventId, u64)) {
        let Some(contact) = self.contacts.get_mut(&chat) else {
            return;
        };
        let wishes = &mut contact.wishes;
        if is_newer((at, id), (wishes.ours_at, wishes.ours_event)) {
            (wishes.ours, wishes.ours_at, wishes.ours_event) = (life, at, id.0);
            self.unsaved.mark(Part::Contact(chat));
        }
    }
}
