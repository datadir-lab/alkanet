// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Answers and reactions in pretended chats.

use crate::pretended::Pretended;
use alkanet_envelope_core::EventId;
use alkanet_messaging_core::Notes;
use alkanet_messaging_ui::{ChatId, Noting};

pub fn notes(index: u8) -> Notes {
    let nothing = Notes::default();
    match index {
        1 => Notes {
            theirs: "❤️".to_owned(),
            ..nothing
        },
        5 => Notes {
            answers: Some(EventId([2; 16])),
            changed_at: 1,
            ..nothing
        },
        _ => nothing,
    }
}

impl Noting for Pretended {
    fn reply(&mut self, _: ChatId, _: EventId, _: &str) -> Result<(), String> {
        Ok(())
    }

    fn react(&mut self, _: ChatId, _: EventId, _: &str) -> Result<(), String> {
        Ok(())
    }

    fn change(&mut self, _: ChatId, _: EventId, _: &str) -> Result<(), String> {
        Ok(())
    }

    fn take_back(&mut self, _: ChatId, _: EventId) -> Result<(), String> {
        Ok(())
    }

    fn delete_message(&mut self, _: ChatId, _: EventId) -> Result<(), String> {
        Ok(())
    }
}
