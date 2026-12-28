// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What the screens need to act on single messages. See ADR-0043.

use crate::chat_id::ChatId;
use alkanet_envelope_core::EventId;
use alkanet_messaging_core::Label;

/// What a person can do with a message. Errors are sentences for people.
pub trait Noting {
    /// # Errors
    /// If the message is gone, the text is too long, or the contact is unknown or blocked.
    fn reply(&mut self, to: ChatId, of: EventId, text: &str) -> Result<(), String>;

    /// Replaces our reaction. Empty for none.
    ///
    /// # Errors
    /// If the message is gone, or the contact is unknown or blocked.
    fn react(&mut self, with: ChatId, of: EventId, sign: &str) -> Result<(), String>;

    /// # Errors
    /// If it is not ours, or too old.
    fn change(&mut self, with: ChatId, of: EventId, text: &str) -> Result<(), String>;

    /// Deletes our message on both devices, if the other one follows.
    ///
    /// # Errors
    /// If it is not ours, or gone.
    fn take_back(&mut self, with: ChatId, of: EventId) -> Result<(), String>;

    /// Deletes a message only here.
    ///
    /// # Errors
    /// If it is gone.
    fn delete_message(&mut self, with: ChatId, of: EventId) -> Result<(), String>;

    /// Stars a message, or removes the star. Nobody is told.
    ///
    /// # Errors
    /// If it is gone.
    fn star(&mut self, with: ChatId, of: EventId, on: bool) -> Result<(), String>;

    /// Labels a chat, or removes the label. Nobody is told.
    ///
    /// # Errors
    /// If the contact is unknown, or waits for our answer.
    fn label(&mut self, with: ChatId, label: Label, on: bool) -> Result<(), String>;
}

/// What the text field is for, if not for a new message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Reply(EventId),
    Change(EventId),
}

impl Purpose {
    pub(crate) const fn of(self) -> EventId {
        match self {
            Self::Reply(of) | Self::Change(of) => of,
        }
    }
}
