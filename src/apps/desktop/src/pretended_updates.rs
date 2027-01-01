// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Pretended updates, for pictures of the Updates page. See ADR-0066.

use crate::pretended::{Pretended, chat_id, message};
use crate::scenes::Scene;
use alkanet_envelope_core::EventId;
use alkanet_messaging_core::State;
use alkanet_messaging_ui::{Backend, ChatId, Panel, Refusal, Screen, Shown, Start, Updating};

/// Updates from pretended people, and our own. An empty text is a picture.
pub const UPDATES: [(u8, &str, &str); 3] = [
    (1, "Ben", "Choir practice moved to Thursday"),
    (5, "Omar", ""),
    (2, "Chidi", "Back from the lake, sunburnt and happy"),
];
pub const OURS: &str = "The first tomatoes are red at last";
/// What the pretended person is writing as an update.
pub const DRAFT: &str = "Picked the first beans too";

/// Added to [`crate::scenes::SCENES`] when the window is made.
pub const SCENES: &[Scene] = &[
    ("updates-nobody", nobody),
    ("updates-choose", choose),
    ("updates-write", write),
    ("updates-received", received),
    ("updates-ours", ours),
    ("updates-later", later),
];

/// How far the pretended person got.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    /// Nobody is chosen yet.
    #[default]
    Nobody,
    /// Three are chosen, and more could be.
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
        picture: text.is_empty().then(|| {
            let chat = from.map_or(1, |(chat, _)| chat);
            (
                chat_id(chat),
                message((chat, number), 0, &("", State::Received)),
            )
        }),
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
            // The same three everywhere, so that the pictures agree.
            _ => vec![chat_id(1), chat_id(3), chat_id(5)],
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

/// The Updates page, or the question who gets them.
fn scene(screen: &mut Screen, stage: Stage, panel: Panel) {
    let connect = Box::new(move |_: &Start<'_>| -> Result<Box<dyn Backend>, Refusal> {
        Ok(Box::new(Pretended {
            stage,
            ..Pretended::default()
        }))
    });
    *screen = Screen::new(connect, true, 12);
    let _ = screen.enter();
    screen.open = Some(chat_id(1));
    screen.panel = panel;
    screen.refresh();
}

pub fn nobody(screen: &mut Screen) {
    scene(screen, Stage::Nobody, Panel::Updates);
}

pub fn choose(screen: &mut Screen) {
    scene(screen, Stage::Choosing, Panel::Audience);
}

pub fn write(screen: &mut Screen) {
    scene(screen, Stage::Writing, Panel::Updates);
    screen.sharing.posting.text = rune::TextEdit::new(DRAFT);
    screen.sharing.posting.has_picture = true;
}

pub fn received(screen: &mut Screen) {
    scene(screen, Stage::Received, Panel::Updates);
}

pub fn ours(screen: &mut Screen) {
    scene(screen, Stage::Ours, Panel::Updates);
}

pub fn later(screen: &mut Screen) {
    scene(screen, Stage::Later, Panel::Updates);
}
