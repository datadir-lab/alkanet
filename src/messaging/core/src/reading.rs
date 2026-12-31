// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Which messages we have looked at. It stays on this device, and nobody is told.

use crate::client::{Client, CommandError};
use crate::contact::{Contact, State};
use crate::labels::Label;
use crate::records::Part;
use alkanet_crypto_core::{Identity, Sessions};

impl Contact {
    /// How many messages from them are new to us.
    #[must_use]
    pub fn unread(&self) -> usize {
        let new = self.messages.iter().skip(self.read);
        new.filter(|message| message.state == State::Received && message.notes.ends_at != 1)
            .filter(|message| message.notes.update.is_none())
            .count()
    }
}

impl<S: Sessions> Client<S> {
    /// We have looked at everything in this chat.
    ///
    /// # Errors
    /// If there is no such contact.
    pub fn mark_read(&mut self, with: Identity) -> Result<(), CommandError> {
        let contact = self.contacts.get_mut(&with);
        let contact = contact.ok_or(CommandError::UnknownContact)?;
        let labels = contact.labels.with(Label::Unread, false);
        if contact.read != contact.messages.len() || contact.labels != labels {
            contact.read = contact.messages.len();
            contact.labels = labels;
            self.unsaved.mark(Part::Contact(with));
        }
        Ok(())
    }
}
