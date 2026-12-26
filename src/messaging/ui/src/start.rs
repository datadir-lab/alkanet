// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The first screen: who we are, and what this version does not protect.

use crate::Screen;
use crate::parts::{button, field, note, problem};
use rune::tok::{Theme, type_};
use rune::{El, col, text};

/// A relay on the same computer, for trying things out.
pub const DEFAULT_RELAY: &str = "127.0.0.1:4600";

const WARNINGS: [&str; 3] = [
    "This is a test version. Nobody outside has reviewed its security, so do not rely on it.",
    "Messages are end-to-end encrypted, but the connection is direct: relays see your IP address.",
    "Nothing is saved yet. Your identity and messages are gone when you close the app.",
];

pub fn view(screen: &Screen, theme: &Theme) -> El {
    let mut form = col()
        .key("start-form")
        .w(400.0)
        .gap(12.0)
        .child(text("Alkanet").font(type_::TITLE).color(theme.text));
    for warning in WARNINGS {
        form = form.child(note(warning, theme));
    }
    form = form
        .child(field(
            "name",
            "Your name, as others see it",
            &screen.name,
            theme,
            |s| &mut s.name,
        ))
        .child(field(
            "relay",
            "Relay, as host and port",
            &screen.relay,
            theme,
            |s| &mut s.relay,
        ));
    if let Some(problem) = problem(screen) {
        form = form.child(problem);
    }
    form = form.child(button("start", "Start").on_press(Screen::start));
    col().w_full().h_full().center().fill(theme.bg).child(form)
}
