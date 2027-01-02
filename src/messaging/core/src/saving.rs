// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Which changes of a client have to be saved.

use crate::attachments::Attachment;
use crate::client::{Client, CommandError};
use crate::contact::{Contact, Outgoing};
use crate::devices::outgoing_part;
use crate::mailbox::Mailbox;
use crate::noted::Notes;
use crate::profile::write_markers;
use crate::records::{self, Changes, Part, Place, Records};
use crate::searching::Search;
use crate::syncing::Marker;
use crate::unsent::write_unsent;
use alkanet_crypto_core::{CryptoError, Identity, Sessions};
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::sync::Arc;
use alloc::vec::Vec;

/// What changed since it was last saved.
#[derive(Default)]
pub struct Unsaved {
    parts: BTreeSet<Part>,
    forgotten: Vec<Identity>,
    /// The bytes of new pieces. Once they are saved, only the store has them (ADR-0054).
    pieces: BTreeMap<Part, Arc<[u8]>>,
}

impl Unsaved {
    /// How many sessions changed: each sealed or opened message changes one.
    pub fn sessions(&self) -> usize {
        self.parts
            .iter()
            .filter(|part| matches!(part, Part::Session(_)))
            .count()
    }

    pub fn mark(&mut self, part: Part) {
        self.parts.insert(part);
        // Every contact and every device has its chains (ADR-0072), saved from the moment it exists.
        match part {
            Part::Contact(chat) => self.parts.insert(Part::Chains(Some(chat))),
            Part::Keys => self.parts.insert(Part::Chains(None)),
            _ => false,
        };
    }

    /// Marks a new piece, and keeps its bytes until it is saved.
    pub fn keep(&mut self, part: Part, bytes: Arc<[u8]>) {
        self.mark(part);
        self.pieces.insert(part, bytes);
    }

    pub fn piece(&self, part: Part) -> Option<&Arc<[u8]>> {
        self.pieces.get(&part)
    }

    /// Lets go of the bytes of an erased piece, so that it is not in memory any more.
    pub fn erase(&mut self, part: Part) {
        self.mark(part);
        self.pieces.remove(&part);
    }

    /// How many bytes of pieces wait to be saved.
    pub fn bytes(&self) -> usize {
        self.pieces.values().map(|piece| piece.len()).sum()
    }

    fn forget(&mut self, chat: Identity) {
        self.parts.retain(|part| part.chat() != Some(chat));
        self.pieces.retain(|part, _| part.chat() != Some(chat));
        self.forgotten.push(chat);
    }
}

impl<S: Sessions> Client<S> {
    /// What to save now. Until it is saved, nothing that [`Client::due`] returns may be sent.
    ///
    /// # Errors
    /// If keys cannot be written as bytes.
    pub fn changes(&self) -> Result<Changes, CryptoError> {
        let mut changes = Changes {
            forgotten: self.unsaved.forgotten.clone(),
            ..Changes::default()
        };
        for part in &self.unsaved.parts {
            if self.is_saved_piece(*part) {
                continue;
            }
            let value = self.value(*part)?;
            changes.records.insert(part.place(), value);
        }
        Ok(changes)
    }

    /// Call this once everything in [`Client::changes`] is saved. The bytes of new pieces are dropped then: from
    /// now on, they are read from the store.
    pub fn saved(&mut self) {
        self.unsaved = Unsaved::default();
    }

    /// How many bytes of pictures and recordings are in memory, because they are not saved yet.
    #[must_use]
    pub fn unsaved_bytes(&self) -> usize {
        self.unsaved.bytes()
    }

    /// Everything that has to be on disk when no changes are left, apart from the pieces of pictures and
    /// recordings, which [`Client::pieces`] lists. Tests compare the two.
    ///
    /// # Errors
    /// If keys cannot be written as bytes.
    pub fn everything(&self) -> Result<Records, CryptoError> {
        let mut records = Records::new();
        let parts = self.parts().into_iter();
        for part in parts.filter(|part| !part.is_piece()) {
            if let Some(value) = self.value(part)? {
                records.insert(part.place(), value);
            }
        }
        Ok(records)
    }

    /// The places of all pieces that have to be in the store.
    #[must_use]
    pub fn pieces(&self) -> BTreeSet<Place> {
        let parts = self.parts().into_iter();
        let pieces = parts.filter(|part| part.is_piece());
        pieces.map(Part::place).collect()
    }

    /// A piece that is there, and only the store has its bytes. It cannot have changed.
    fn is_saved_piece(&self, part: Part) -> bool {
        if let Part::Portrait(chat) = part {
            let kept = self
                .contacts
                .get(&chat)
                .and_then(|contact| contact.portrait);
            return kept.is_some() && self.unsaved.piece(part).is_none();
        }
        let Part::Piece(chat, position, number) = part else {
            return false;
        };
        let contact = self.contacts.get(&chat);
        let message = contact.and_then(|contact| contact.message(position));
        let is_there = message.and_then(|message| message.attachment.as_ref());
        is_there.is_some_and(|it| it.has(number)) && self.unsaved.piece(part).is_none()
    }

    /// Deletes a contact and the chat. The other person is not told.
    ///
    /// # Errors
    /// If there is no such contact.
    pub fn forget(&mut self, contact: Identity) -> Result<(), CommandError> {
        if !self.contacts.contains_key(&contact) {
            return Err(CommandError::UnknownContact);
        }
        self.drop_chat(contact);
        // Our other devices are told with the next work, and delete it too.
        self.deleted.retain(|marker| marker.chat != contact);
        self.deleted.push(Marker {
            chat: contact,
            at: None,
        });
        self.unsaved.mark(Part::Profile);
        Ok(())
    }

    /// Deletes the chat here, without telling anyone.
    pub(crate) fn drop_chat(&mut self, contact: Identity) {
        self.contacts.remove(&contact);
        self.mailboxes
            .retain(|mailbox| mailbox.owner != Some(contact));
        self.moving_forget(contact);
        self.sessions.forget(contact);
        self.unsaved.forget(contact);
        // If we meet them again, our other devices are told again.
        self.told.retain(|(chat, _)| *chat != contact);
    }

    fn parts(&self) -> Vec<Part> {
        let mut parts = [
            Part::Profile,
            Part::Keys,
            Part::Account,
            Part::Recovery,
            Part::Chains(None),
            Part::Moving,
        ]
        .to_vec();
        let mailboxes = self.mailboxes.iter();
        parts.extend(mailboxes.map(Mailbox::part));
        let searches = self.searches.iter();
        parts.extend(searches.map(|search| Part::Search(search.public.address)));
        let me = self.me();
        for (device, peer) in &self.own_devices {
            parts.extend([Part::Peer(me, *device), Part::Session(*device)]);
            let waiting = peer.outbox.iter();
            parts.extend(waiting.map(|(sealed, _)| Part::PeerOutgoing(me, *device, sealed.number)));
        }
        for (chat, contact) in &self.contacts {
            parts.extend([
                Part::Contact(*chat),
                Part::Session(*chat),
                Part::Chains(Some(*chat)),
            ]);
            for (at, message) in (0..).zip(&contact.messages) {
                parts.push(Part::Message(*chat, at));
                let pieces = message.attachment.iter().flat_map(Attachment::numbers);
                parts.extend(pieces.map(|piece| Part::Piece(*chat, at, piece)));
                let is_noted = message.notes != Notes::default();
                parts.extend(is_noted.then_some(Part::Notes(*chat, at)));
            }
            parts.extend(contact.portrait.map(|_| Part::Portrait(*chat)));
            for lane in contact.lanes(*chat) {
                if lane.device != *chat {
                    parts.extend([Part::Peer(*chat, lane.device), Part::Session(lane.device)]);
                }
                let waiting = lane.outbox.iter();
                let part = |(sealed, _): &(Outgoing, _)| {
                    outgoing_part((*chat, lane.device), sealed.number)
                };
                parts.extend(waiting.map(part));
            }
        }
        parts
    }

    /// The bytes of a new piece or picture of a contact, while it is still there and not saved.
    fn kept_bytes(&self, part: Part) -> Option<&Arc<[u8]>> {
        let contact = self.contacts.get(&part.chat()?)?;
        let is_there = match part {
            Part::Piece(_, position, number) => {
                let picture = contact.message(position)?.attachment.as_ref();
                picture.is_some_and(|it| it.has(number))
            }
            _ => contact.portrait.is_some(),
        };
        self.unsaved.piece(part).filter(|_| is_there)
    }

    /// The current value, or `None` if this does not exist any more.
    fn value(&self, part: Part) -> Result<Option<Vec<u8>>, CryptoError> {
        let contact = part.chat().and_then(|chat| self.contacts.get(&chat));
        let writer = match part {
            Part::Profile => {
                let writer = self.profile.write(self.mode, self.own.id());
                let writer = writer.byte(self.is_public.into());
                let writer = self.portrait.write(writer.byte(self.habits.number()));
                let writer = write_markers(writer, &self.deleted);
                Some(write_unsent(writer, &self.unsent))
            }
            Part::Keys => Some(records::write().sized(&self.sessions.save()?)),
            Part::Account => {
                let own = self.own.save();
                Some(records::write().sized(&own.main).sized(&own.proof))
            }
            Part::Recovery => Some(records::write().sized(&self.own.save().recovery)),
            Part::Contact(_) => contact.map(Contact::write),
            Part::Chains(None) => Some(self.own_chains.write(records::write())),
            Part::Chains(Some(_)) => contact.map(|contact| contact.chains.write(records::write())),
            Part::Session(chat) => match self.sessions.save_session(chat) {
                Ok(session) => Some(records::write().sized(&session)),
                Err(CryptoError::NoSession) => None,
                Err(error) => return Err(error),
            },
            Part::Mailbox(..) | Part::Public(_) => {
                let mut mailboxes = self.mailboxes.iter();
                mailboxes.find(|one| one.part() == part).map(Mailbox::write)
            }
            Part::Moving => self.moving.write(),
            Part::Search(address) => {
                let mut searches = self.searches.iter();
                let wanted = searches.find(|search| search.public.address == address);
                wanted.map(Search::write)
            }
            Part::Message(_, position) => {
                contact.and_then(|contact| Some(contact.message(position)?.write()))
            }
            Part::Notes(_, position) => {
                contact.and_then(|contact| Some(contact.message(position)?.notes.write()))
            }
            Part::Piece(..) | Part::Portrait(_) => self
                .kept_bytes(part)
                .map(|piece| records::write().sized(piece)),
            Part::Peer(..) | Part::PeerOutgoing(..) => self.peer_value(part),
            Part::Outgoing(_, number) => contact.and_then(|contact| {
                let mut waiting = contact.outbox.iter();
                let wanted = waiting.find(|(sealed, _)| sealed.number == number);
                wanted.map(|(sealed, mode)| sealed.write(*mode))
            }),
        };
        Ok(writer.map(alkanet_envelope_core::Writer::finish))
    }
}
