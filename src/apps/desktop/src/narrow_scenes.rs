// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Screens of a narrow window, such as a phone, after a chat was pressed in the list:
//! `--snap screen.png --scene chat-narrow --size 360x780`.

use crate::pretended::chat_id;
use crate::scene_start::chat;
use crate::scenes::Scene;
use alkanet_messaging_ui::{Panel, Screen};

/// Added to [`crate::scenes::SCENES`] when the window is made.
pub const SCENES: &[Scene] = &[("chat-narrow", pressed), ("about-narrow", about)];

/// The first chat, pressed in the list.
fn pressed(screen: &mut Screen) {
    chat(screen);
    screen.show_chat(chat_id(1));
}

/// The page about the first contact, from its chat.
fn about(screen: &mut Screen) {
    let mut scenes = crate::scenes::SCENES.iter();
    let (_, about) = scenes
        .find(|(name, _)| *name == "about")
        .expect("it exists");
    about(screen);
    screen.show_chat(chat_id(1));
    screen.panel = Panel::About;
}
