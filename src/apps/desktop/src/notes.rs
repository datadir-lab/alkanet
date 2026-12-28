// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What people do with single messages. See ADR-0043.

use crate::errors::explain;
use crate::running::Running;
use alkanet_envelope_core::{EventId, Life};
use alkanet_messaging_core::{CommandError, Label, Message};
use alkanet_messaging_ui::{Chat, ChatId, Noting};

impl Noting for Running {
    fn reply(&mut self, to: ChatId, of: EventId, text: &str) -> Result<(), String> {
        let device = self.of(to.account)?;
        let sent = device.act(|client, moment| client.reply(to.with, of, text, moment));
        sent.map(drop).map_err(explain)
    }

    fn react(&mut self, with: ChatId, of: EventId, sign: &str) -> Result<(), String> {
        let device = self.of(with.account)?;
        let sent = device.act(|client, moment| client.react(with.with, of, sign, moment));
        sent.map_err(explain)
    }

    fn change(&mut self, with: ChatId, of: EventId, text: &str) -> Result<(), String> {
        let device = self.of(with.account)?;
        let changed = device.act(|client, moment| client.change(with.with, of, text, moment));
        changed.map_err(explain)
    }

    fn take_back(&mut self, with: ChatId, of: EventId) -> Result<(), String> {
        let device = self.of(with.account)?;
        let taken = device.act(|client, moment| client.take_back(with.with, of, moment));
        taken.map_err(explain)
    }

    fn delete_message(&mut self, with: ChatId, of: EventId) -> Result<(), String> {
        let device = self.of(with.account)?;
        let deleted = device.act(|client, _| client.delete_message(with.with, of));
        deleted.map_err(explain)
    }

    fn star(&mut self, with: ChatId, of: EventId, on: bool) -> Result<(), String> {
        let device = self.of(with.account)?;
        let starred = device.act(|client, _| client.star(with.with, of, on));
        starred.map_err(explain)
    }

    fn label(&mut self, with: ChatId, label: Label, on: bool) -> Result<(), String> {
        let device = self.of(with.account)?;
        let labelled = device.act(|client, _| client.label(with.with, label, on));
        labelled.map_err(explain)
    }

    fn forward(&mut self, (from, of): (ChatId, EventId), to: &[ChatId]) -> Result<(), String> {
        // Nobody may find out that two accounts belong together.
        if to.iter().any(|chat| chat.account != from.account) {
            return Err(explain(CommandError::UnknownContact));
        }
        let to: Vec<_> = to.iter().map(|chat| chat.with).collect();
        let device = self.of(from.account)?;
        let sent = device.act(|client, moment| client.forward((from.with, of), &to, moment));
        sent.map_err(explain)
    }

    fn set_life(&mut self, with: ChatId, life: Option<Life>) -> Result<(), String> {
        let device = self.of(with.account)?;
        let set = device.act(|client, moment| client.set_life(with.with, life, moment));
        set.map_err(explain)
    }

    fn tidy(&mut self, chats: &[Chat]) {
        let is_there = |with: ChatId, of: EventId| {
            let mut chats = chats.iter().filter(|chat| chat.with == with);
            let is_it = |message: &Message| message.id == of && !message.notes.is_gone;
            let mut opened = self.opened.iter();
            opened.any(|(chat, message)| (*chat, message.id) == (with, of))
                || chats.any(|chat| chat.messages.iter().any(is_it))
        };
        self.pictures.keep(is_there);
        self.voices.keep(is_there);
    }
}
