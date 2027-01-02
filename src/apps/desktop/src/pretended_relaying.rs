// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A pretended move to another relay, and its pictures (ADR-0073).

use crate::pretended::{Pretended, chat_id};
use crate::scenes::Scene;
use alkanet_messaging_ui::{Backend, Moving, Panel, Relaying, Screen};
use rune::TextEdit;
use std::cell::Cell;

/// How far the pretended move is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Stage {
    #[default]
    Before,
    /// The app uses Tor, and the relay being entered has no onion address.
    WithTor,
    Moving,
    /// At a relay with an onion address, in fast mode.
    Moved,
}

thread_local! {
    static STAGE: Cell<Stage> = const { Cell::new(Stage::Before) };
}

impl Relaying for Pretended {
    fn move_relay(&mut self, _: &str) -> Result<(), String> {
        STAGE.set(Stage::Moving);
        Ok(())
    }

    fn moving(&self) -> Option<Moving> {
        let chats = self.chats();
        let named = chats.iter().filter(|chat| !chat.name.is_empty());
        let waiting = named.skip(2).take(2).map(|chat| chat.name.clone());
        (STAGE.get() == Stage::Moving).then(|| Moving {
            moved: 3,
            waiting: waiting.collect(),
        })
    }

    fn could_be_private(&self) -> bool {
        STAGE.get() == Stage::Moved
    }

    fn uses_tor(&self) -> bool {
        STAGE.get() == Stage::WithTor
    }

    fn use_tor(&mut self) {
        STAGE.set(Stage::Before);
    }

    fn public_elsewhere(&self) -> bool {
        STAGE.get() == Stage::Moving
    }
}

/// Added to [`crate::scenes::SCENES`] when the window is made.
pub const SCENES: &[Scene] = &[
    ("relay", |screen| me(screen, Stage::Before)),
    ("relay-form", |screen| {
        me(screen, Stage::WithTor);
        screen.relay = TextEdit::new(DIRECT);
        screen.panel = Panel::Relay;
    }),
    ("relay-confirm", |screen| {
        me(screen, Stage::Before);
        screen.relay = TextEdit::new(DIRECT);
        screen.panel = Panel::MoveRelay;
    }),
    ("relay-moving", |screen| me(screen, Stage::Moving)),
    ("relay-tor", |screen| me(screen, Stage::Moved)),
];

/// A test relay without an onion address, with a test key.
pub const DIRECT: &str =
    "new-relay.example:4600#0707070707070707070707070707070707070707070707070707070707070707";

fn me(screen: &mut Screen, stage: Stage) {
    STAGE.set(stage);
    let mut scenes = crate::scenes::SCENES.iter();
    let (_, own_page) = scenes.find(|(name, _)| *name == "me").expect("it exists");
    own_page(screen);
    // On a narrow window, the main area instead of the list.
    screen.show_chat(chat_id(1));
    screen.panel = Panel::Me;
}
