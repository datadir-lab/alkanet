// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What the screens need to act on single messages. See ADR-0043.

use crate::chat_id::ChatId;
use crate::chats::Chat;
use crate::screen::Screen;
use alkanet_envelope_core::{EventId, Life};
use alkanet_messaging_core::Label;
use rune::TextEdit;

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

    /// Sends a message to other chats of the same account.
    ///
    /// # Errors
    /// If it cannot be forwarded, or one of them cannot be written to. Then nobody gets it.
    fn forward(&mut self, message: (ChatId, EventId), to: &[ChatId]) -> Result<(), String>;

    /// Says how long new messages in this chat should stay. `None` for ever.
    ///
    /// # Errors
    /// If the contact is unknown, blocked, or has not accepted us.
    fn set_life(&mut self, with: ChatId, life: Option<Life>) -> Result<(), String>;

    /// Drops all copies of what is not in these chats any more, like pictures and sound that are ready to be shown.
    fn tidy(&mut self, chats: &[Chat]);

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

impl Screen {
    /// Sends what is in the text field, for its purpose.
    pub(crate) fn send(&mut self) {
        let text = self.draft.text.trim().to_owned();
        let Some(to) = self.open.filter(|_| !text.is_empty()) else {
            return;
        };
        let purpose = self.purpose;
        let sent = self.attempt(|backend| match purpose {
            Some(Purpose::Reply(of)) => backend.reply(to, of, &text),
            Some(Purpose::Change(of)) => backend.change(to, of, &text),
            None => backend.write(to, &text),
        });
        if sent.is_some() {
            self.purpose = None;
            self.draft = TextEdit::default();
            self.problem = None;
            self.refresh();
        }
    }
}
