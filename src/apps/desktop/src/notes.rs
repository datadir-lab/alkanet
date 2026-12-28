// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What people do with single messages. See ADR-0043.

use crate::errors::explain;
use crate::running::Running;
use alkanet_envelope_core::EventId;
use alkanet_messaging_core::Label;
use alkanet_messaging_ui::{ChatId, Noting};

impl Running {
    /// Pictures and sound of it are in memory apart from the chat.
    fn forget_message(&mut self, chat: ChatId, message: EventId) {
        self.pictures.forget_one(chat, message);
        self.voices.forget_one(chat, message);
    }
}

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
        self.forget_message(with, of);
        taken.map_err(explain)
    }

    fn delete_message(&mut self, with: ChatId, of: EventId) -> Result<(), String> {
        let device = self.of(with.account)?;
        let deleted = device.act(|client, _| client.delete_message(with.with, of));
        self.forget_message(with, of);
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
}
