// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Which changes of a client have to be saved.

use crate::attachments::Attachment;
use crate::client::{Client, CommandError};
use crate::contact::Contact;
use crate::mailbox::Mailbox;
use crate::notes::Notes;
use crate::records::{self, Changes, Part, Records};
use crate::searching::Search;
use alkanet_crypto_core::{CryptoError, Identity, Sessions};
use alloc::collections::BTreeSet;
use alloc::vec::Vec;

/// What changed since it was last saved.
#[derive(Default)]
pub struct Unsaved {
    parts: BTreeSet<Part>,
    forgotten: Vec<Identity>,
}

impl Unsaved {
    pub fn mark(&mut self, part: Part) {
        self.parts.insert(part);
    }

    fn forget(&mut self, chat: Identity) {
        self.parts.retain(|part| part.chat() != Some(chat));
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
            let value = self.value(*part)?;
            changes.records.insert(part.place(), value);
        }
        Ok(changes)
    }

    /// Call this once everything in [`Client::changes`] is saved.
    pub fn saved(&mut self) {
        self.unsaved = Unsaved::default();
    }

    /// Everything that has to be on disk when no changes are left. Tests compare the two.
    ///
    /// # Errors
    /// If keys cannot be written as bytes.
    pub fn everything(&self) -> Result<Records, CryptoError> {
        let mut records = Records::new();
        for part in self.parts() {
            if let Some(value) = self.value(part)? {
                records.insert(part.place(), value);
            }
        }
        Ok(records)
    }

    /// Deletes a contact and the chat. The other person is not told.
    ///
    /// # Errors
    /// If there is no such contact.
    pub fn forget(&mut self, contact: Identity) -> Result<(), CommandError> {
        let known = self.contacts.remove(&contact);
        known.ok_or(CommandError::UnknownContact)?;
        self.mailboxes
            .retain(|mailbox| mailbox.owner != Some(contact));
        self.sessions.forget(contact);
        self.unsaved.forget(contact);
        Ok(())
    }

    fn parts(&self) -> Vec<Part> {
        let mut parts = [Part::Profile, Part::Keys, Part::Account, Part::Recovery].to_vec();
        let mailboxes = self.mailboxes.iter();
        parts.extend(mailboxes.map(Mailbox::part));
        let searches = self.searches.iter();
        parts.extend(searches.map(|search| Part::Search(search.public.address)));
        for (chat, contact) in &self.contacts {
            parts.extend([Part::Contact(*chat), Part::Session(*chat)]);
            for (at, message) in (0..).zip(&contact.messages) {
                parts.push(Part::Message(*chat, at));
                let pieces = message.attachment.iter().flat_map(Attachment::numbers);
                parts.extend(pieces.map(|piece| Part::Piece(*chat, at, piece)));
                let is_noted = message.notes != Notes::default();
                parts.extend(is_noted.then_some(Part::Notes(*chat, at)));
            }
            let waiting = contact.outbox.iter();
            parts.extend(waiting.map(|(sealed, _)| Part::Outgoing(*chat, sealed.number)));
        }
        parts
    }

    /// The current value, or `None` if this does not exist any more.
    fn value(&self, part: Part) -> Result<Option<Vec<u8>>, CryptoError> {
        let contact = part.chat().and_then(|chat| self.contacts.get(&chat));
        let writer = match part {
            Part::Profile => {
                let writer = self.profile.write(self.mode, self.own.id());
                Some(if self.is_public {
                    writer.byte(1)
                } else {
                    writer
                })
            }
            Part::Keys => Some(records::write().sized(&self.sessions.save()?)),
            Part::Account => {
                let own = self.own.save();
                Some(records::write().sized(&own.main).sized(&own.proof))
            }
            Part::Recovery => Some(records::write().sized(&self.own.save().recovery)),
            Part::Contact(_) => contact.map(Contact::write),
            Part::Session(chat) => match self.sessions.save_session(chat) {
                Ok(session) => Some(records::write().sized(&session)),
                Err(CryptoError::NoSession) => None,
                Err(error) => return Err(error),
            },
            Part::Mailbox(..) | Part::Public(_) => {
                let mut mailboxes = self.mailboxes.iter();
                mailboxes.find(|one| one.part() == part).map(Mailbox::write)
            }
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
            Part::Piece(_, position, number) => contact.and_then(|contact| {
                let picture = contact.message(position)?.attachment.as_ref();
                picture?.write_piece(number)
            }),
            Part::Outgoing(_, number) => contact.and_then(|contact| {
                let mut waiting = contact.outbox.iter();
                let wanted = waiting.find(|(sealed, _)| sealed.number == number);
                wanted.map(|(sealed, mode)| sealed.write(*mode))
            }),
        };
        Ok(writer.map(alkanet_envelope_core::Writer::finish))
    }
}
