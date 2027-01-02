// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! How we keep our chats in order. Our own devices are told; contacts are not. See ADR-0044.

use crate::client::{Client, CommandError};
use crate::contact::Contact;
use crate::fading::Wishes;
use crate::records::Part;
use crate::versions::Kind;
use crate::who::Standing;
use alkanet_crypto_core::{Identity, Sessions};
use alkanet_envelope_core::{EventId, FormatError, Reader, Writer};

/// The numbers are saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Label {
    /// Stays above the others.
    Pinned = 1,
    /// New messages do not ask for attention.
    Muted = 2,
    /// Not in the list of chats, also when something new arrives.
    Archived = 4,
    /// We want to come back to it. Looking at the chat removes this.
    Unread = 8,
}

/// The labels of one chat.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Labels(u8);

impl Labels {
    #[must_use]
    pub const fn has(self, label: Label) -> bool {
        self.0 & label as u8 != 0
    }

    /// As saved and shared. Unknown bits are dropped.
    pub(crate) const fn from_number(number: u8) -> Self {
        Self(number & 15)
    }

    pub(crate) const fn number(self) -> u8 {
        self.0
    }

    #[must_use]
    pub const fn with(self, label: Label, on: bool) -> Self {
        if on {
            Self(self.0 | label as u8)
        } else {
            Self(self.0 & !(label as u8))
        }
    }
}

impl Contact {
    /// What we did with this chat. It is the end of its record.
    pub(crate) fn write_ours(&self, writer: Writer) -> Writer {
        let writer = writer.byte(self.asked.into());
        let writer = writer.number(self.read as u64).byte(self.labels.0);
        self.wishes.write(writer)
    }

    /// Whether we chose them for our updates, and whether we hide theirs. After the pictures, so records from
    /// before updates still read.
    pub(crate) fn write_updates(&self, writer: Writer) -> Writer {
        writer.byte(u8::from(self.updates.chosen) | u8::from(self.updates.hidden) << 1)
    }

    pub(crate) fn read_updates(&mut self, value: &mut Reader<'_>) -> Result<(), FormatError> {
        let updates = if value.is_empty() { 0 } else { value.byte()? };
        (self.updates.chosen, self.updates.hidden) = (updates & 1 != 0, updates & 2 != 0);
        Ok(())
    }

    pub(crate) fn read_ours(&mut self, value: &mut Reader<'_>) -> Result<(), FormatError> {
        self.asked = !value.is_empty() && value.byte()? == 1;
        // Nothing is new after an update that starts to count.
        self.read = if value.is_empty() {
            usize::MAX
        } else {
            usize::try_from(value.number()?).map_err(|_| FormatError::Invalid)?
        };
        if !value.is_empty() {
            self.labels = Labels(value.byte()?);
        }
        self.wishes = Wishes::read(value)?;
        Ok(())
    }
}

impl<S: Sessions> Client<S> {
    /// Puts a label on a chat, or removes it.
    ///
    /// # Errors
    /// If there is no such contact, or they wait for our answer. Otherwise a request could be overlooked.
    pub fn label(&mut self, with: Identity, label: Label, on: bool) -> Result<(), CommandError> {
        let contact = self.contacts.get_mut(&with);
        let contact = contact.ok_or(CommandError::UnknownContact)?;
        if contact.standing(with) == Standing::Requested {
            return Err(CommandError::NotPossible);
        }
        contact.labels = contact.labels.with(label, on);
        self.changed(with, Kind::Labels);
        Ok(())
    }

    /// Stars a message, to find it again, or removes the star.
    ///
    /// # Errors
    /// If the message is gone.
    pub fn star(&mut self, with: Identity, of: EventId, on: bool) -> Result<(), CommandError> {
        let contact = self.contacts.get_mut(&with);
        let contact = contact.ok_or(CommandError::UnknownContact)?;
        let (position, message) = contact.find(of).ok_or(CommandError::NotPossible)?;
        message.notes.is_starred = on;
        self.unsaved.mark(Part::Notes(with, position));
        Ok(())
    }
}
