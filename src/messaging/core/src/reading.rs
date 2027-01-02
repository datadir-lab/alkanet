// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Which messages we have looked at. Our own devices are told what we read; contacts are not.

use crate::client::{Client, CommandError};
use crate::contact::{Contact, Message, State};
use crate::labels::Label;
use crate::records::Part;
use crate::syncing::{EARLY_FOR, MAX_EARLY};
use alkanet_crypto_core::{Identity, Sessions};
use alkanet_envelope_core::EventId;
use alloc::vec::Vec;

impl Contact {
    /// How many messages from them are new to us.
    #[must_use]
    pub fn unread(&self) -> usize {
        let new = self.messages.iter().skip(self.read);
        new.filter(|message| self.is_unread(message)).count()
    }

    fn is_unread(&self, message: &Message) -> bool {
        message.state == State::Received
            && message.notes.ends_at != 1
            && message.notes.update.is_none()
            && !self.shared.read_ids.contains(&message.id)
    }

    /// A message arrived. If another own device read it already, it is read here too.
    pub(crate) fn arrived_read(&mut self, id: EventId) {
        if self.shared.early.remove(&id).is_some() {
            self.shared.read_ids.insert(id);
        }
    }

    /// Moves the read position over what is read, so that the set of read messages stays small.
    fn compact(&mut self) {
        while let Some(message) = self.messages.get(self.read) {
            let is_read = self.shared.read_ids.remove(&message.id);
            if message.state == State::Received && !is_read {
                break;
            }
            self.read += 1;
        }
        let after = &self.messages[self.read.min(self.messages.len())..];
        let shared = &mut self.shared;
        shared
            .read_ids
            .retain(|id| after.iter().any(|message| message.id == *id));
    }
}

impl<S: Sessions> Client<S> {
    /// We have looked at everything in this chat.
    ///
    /// # Errors
    /// If there is no such contact.
    pub fn mark_read(&mut self, with: Identity) -> Result<(), CommandError> {
        let has_own = !self.own_listed().is_empty();
        let contact = self.contacts.get_mut(&with);
        let contact = contact.ok_or(CommandError::UnknownContact)?;
        let labels = contact.labels.with(Label::Unread, false);
        let new = contact.messages.iter().skip(contact.read);
        let fresh: Vec<EventId> = new
            .filter(|message| contact.is_unread(message))
            .map(|message| message.id)
            .collect();
        if contact.read != contact.messages.len() || contact.labels != labels {
            contact.read = contact.messages.len();
            contact.labels = labels;
            contact.shared.read_ids.clear();
            self.unsaved.mark(Part::Contact(with));
        }
        if has_own && !fresh.is_empty() {
            contact.shared.reading.extend(fresh);
        }
        Ok(())
    }

    /// Another own device read these messages of the chat. Those that did not arrive yet are read when they do.
    pub(crate) fn read_elsewhere(&mut self, chat: Identity, ids: &[EventId], now: u64) {
        let Some(contact) = self.contacts.get_mut(&chat) else {
            return;
        };
        let shared = &mut contact.shared;
        shared
            .early
            .retain(|_, heard| heard.saturating_add(EARLY_FOR) > now);
        for id in ids {
            match contact
                .messages
                .iter()
                .position(|message| message.id == *id)
            {
                Some(position) if position >= contact.read => {
                    contact.shared.read_ids.insert(*id);
                }
                None if contact.shared.early.len() < MAX_EARLY => {
                    contact.shared.early.insert(*id, now);
                }
                // Read already, or too many wait.
                _ => {}
            }
        }
        contact.labels = contact.labels.with(Label::Unread, false);
        contact.compact();
        self.unsaved.mark(Part::Contact(chat));
    }
}
