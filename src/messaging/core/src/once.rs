// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Pictures and recordings that can be opened once. See ADR-0046.

use crate::attachments::{Attachment, Wrap};
use crate::client::{Client, CommandError};
use crate::contact::Message;
use crate::records::Part;
use alkanet_crypto_core::{Identity, Moment, Sessions};
use alkanet_envelope_core::{EventId, Media};

impl Message {
    /// Whether this can be opened now, and never again.
    #[must_use]
    pub fn opens_once(&self) -> bool {
        let attachment = self.attachment.as_ref();
        let is_whole = attachment.is_some_and(Attachment::is_whole);
        self.notes.is_once && !self.is_ours() && is_whole
    }
}

impl<S: Sessions> Client<S> {
    /// Like [`Client::attach`], for something that the other device deletes when it is opened. We keep no copy.
    ///
    /// # Errors
    /// The same.
    pub fn attach_once(
        &mut self,
        to: Identity,
        media: Media,
        bytes: &[u8],
        moment: Moment<'_>,
    ) -> Result<EventId, CommandError> {
        self.send_attachment(to, (media, bytes), Wrap::Once, moment)
    }

    /// Takes out what can be opened once. It is erased here before anyone sees it, so that a crash does not give a
    /// second chance. The author is not told.
    ///
    /// # Errors
    /// If it is not there, not whole, or was opened already.
    pub fn open_once(&mut self, with: Identity, of: EventId) -> Result<Message, CommandError> {
        let contact = self.contacts.get_mut(&with);
        let contact = contact.ok_or(CommandError::UnknownContact)?;
        let (position, message) = contact.find(of).ok_or(CommandError::NotPossible)?;
        if !message.opens_once() {
            return Err(CommandError::NotPossible);
        }
        let opened = message.clone();
        self.delete_message(with, of)?;
        let contact = self.contacts.get_mut(&with);
        let mut messages = contact
            .into_iter()
            .flat_map(|contact| &mut contact.messages);
        if let Some(message) = messages.find(|message| message.id == of) {
            message.notes.is_once = true;
            self.unsaved.mark(Part::Notes(with, position));
        }
        Ok(opened)
    }

    /// Only the author of something can say that it opens once.
    pub(crate) fn limit_to_once(&mut self, from: Identity, of: EventId) {
        let contact = self.contacts.get_mut(&from);
        let found = contact.and_then(|contact| contact.find(of));
        let found = found.filter(|(_, message)| !message.is_ours() && message.attachment.is_some());
        if let Some((position, message)) = found {
            message.notes.is_once = true;
            self.unsaved.mark(Part::Notes(from, position));
        }
    }
}
