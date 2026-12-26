// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The first screen: who we are, and what this version does not protect.

use crate::Screen;
use crate::parts::{button, field, note, problem, secret_field};
use rune::tok::{Theme, type_};
use rune::{El, col, row, text};

/// A relay on the same computer, for trying things out.
pub const DEFAULT_RELAY: &str = "127.0.0.1:4600";

const WARNINGS: [&str; 2] = [
    "This is a test version. Nobody outside has reviewed its security, so do not rely on it.",
    "Messages are end-to-end encrypted. Relays see your IP address, unless yours has an onion address: then the \
     app uses Tor, which has to run on this computer.",
];
const NEW: &str = "Your chats are saved on this device, encrypted with a passphrase of at least 12 characters. \
     Nobody can reset it. If you forget it, everything is lost.";
const SAVED: &str = "Your chats on this device are locked.";

pub fn view(screen: &Screen, theme: &Theme) -> El {
    let mut form = col()
        .key("start-form")
        .w(560.0)
        .gap(12.0)
        .child(text("Alkanet").font(type_::TITLE).color(theme.text));
    for warning in WARNINGS {
        form = form.child(note(warning, theme));
    }
    let passphrase = secret_field("passphrase", "Passphrase", &screen.passphrase, theme, |s| {
        &mut s.passphrase
    });
    form = if screen.locked {
        form.child(note(SAVED, theme)).child(passphrase)
    } else {
        form.child(who(screen, theme))
            .child(note(NEW, theme))
            .child(pair(passphrase, repeated(screen, theme)))
    };
    if let Some(problem) = problem(screen) {
        form = form.child(problem);
    }
    let label = if screen.locked { "Unlock" } else { "Start" };
    form = form.child(row().child(button("start", label).on_press(Screen::start)));
    col().w_full().h_full().center().fill(theme.bg).child(form)
}

/// The name and the relay.
fn who(screen: &Screen, theme: &Theme) -> El {
    let name = field(
        "name",
        "Your name, as others see it",
        &screen.name,
        theme,
        |s| &mut s.name,
    );
    let relay = field(
        "relay",
        "Relay, as host and port",
        &screen.relay,
        theme,
        |s| &mut s.relay,
    );
    pair(name, relay)
}

fn repeated(screen: &Screen, theme: &Theme) -> El {
    secret_field(
        "repeated",
        "The same passphrase again",
        &screen.repeated,
        theme,
        |s| &mut s.repeated,
    )
}

/// Two fields next to each other, so that everything fits into the smallest window.
fn pair(first: El, second: El) -> El {
    let half = |field: El| row().grow(1.0).min_w(0.0).child(field);
    row()
        .w_full()
        .gap(12.0)
        .child(half(first))
        .child(half(second))
}
