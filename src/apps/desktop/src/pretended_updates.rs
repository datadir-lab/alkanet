// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Pretended updates, for pictures of the Updates page. See ADR-0056.

use crate::pretended::{OURS, Pretended, UPDATES, chat_id};
use alkanet_envelope_core::EventId;
use alkanet_messaging_ui::{ChatId, Shown, Updating};

/// How far the pretended person got.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    /// Nobody is chosen yet.
    #[default]
    Nobody,
    /// Two are chosen.
    Choosing,
    /// Three are chosen, and two updates are written.
    Writing,
    /// Updates from others.
    Received,
    /// Our update, which two of three got.
    Ours,
    /// A day later.
    Later,
}

fn update(number: u8, from: Option<(u8, &str)>, text: &str) -> Shown {
    Shown {
        id: EventId([number; 16]),
        from: from.map(|(chat, _)| chat_id(chat)),
        name: from.map_or_else(String::new, |(_, name)| name.to_owned()),
        age: u64::from(number) * 37,
        left: 24 * 60 - u64::from(number) * 37,
        text: text.to_owned(),
        is_picture: text.is_empty(),
        delivered: 0,
        sent_to: if from.is_none() { 3 } else { 0 },
    }
}

impl Updating for Pretended {
    fn updates(&self) -> Vec<Shown> {
        match self.stage {
            Stage::Nobody | Stage::Choosing | Stage::Later => Vec::new(),
            Stage::Writing => vec![update(0, None, OURS), update(1, None, "")],
            Stage::Received => (1..)
                .zip(UPDATES)
                .map(|(number, (chat, name, text))| update(number * 2, Some((chat, name)), text))
                .collect(),
            Stage::Ours => vec![Shown {
                delivered: 2,
                sent_to: 3,
                ..update(2, None, OURS)
            }],
        }
    }

    fn audience(&self) -> Vec<ChatId> {
        match self.stage {
            Stage::Nobody => Vec::new(),
            Stage::Choosing => vec![chat_id(1), chat_id(5)],
            _ => vec![chat_id(1), chat_id(2), chat_id(5)],
        }
    }

    fn set_audience(&mut self, _: ChatId, _: bool) -> Result<(), String> {
        Ok(())
    }

    fn post(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }

    fn post_chosen(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn take_back_update(&mut self, _: EventId) -> Result<(), String> {
        Ok(())
    }

    fn hide_updates(&mut self, _: ChatId, _: bool) -> Result<(), String> {
        Ok(())
    }
}
