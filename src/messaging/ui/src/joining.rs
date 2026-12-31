// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Starting from an invite: the new account uses the relay of whoever made it, so nobody has to find a relay
//! first. See ADR-0057.

use crate::parts::{accent, note};
use crate::{Screen, tr};
use rune::tok::{Theme, radius, type_};
use rune::{Align, Color, El, row, text};

/// How a new account starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Starting {
    /// From an invite or a public address, at its relay. Most people start like this.
    Invite,
    /// At a relay that the person knows.
    Relay,
}

impl Screen {
    /// Problems of the other form would only confuse.
    fn choose_start(&mut self, starting: Starting) {
        self.starting = starting;
        self.tried = false;
        self.refused = None;
        self.problem = None;
    }
}

/// Whether someone got an invite, which is the usual way, or knows a relay.
pub fn choice(screen: &Screen, theme: &Theme) -> El {
    let join = ("join", tr!("start.join"));
    let with_relay = ("with-relay", tr!("start.with-relay"));
    row()
        .key("start-choice")
        .role("radiogroup")
        .w_full()
        .gap(8.0)
        .child(option(join, Starting::Invite, screen, theme))
        .child(option(with_relay, Starting::Relay, screen, theme))
}

fn option(
    (key, label): (&'static str, &'static str),
    starting: Starting,
    screen: &Screen,
    theme: &Theme,
) -> El {
    let on = screen.starting == starting;
    let (fill, color) = if on {
        (accent(), Color::WHITE)
    } else {
        (theme.control_track, theme.text)
    };
    let words = text(label)
        .font(type_::LABEL.lh(17.0))
        .color(color)
        .align(Align::Center)
        .w_full()
        .wrap();
    row()
        .key(key)
        .role("radio")
        .checked(on)
        .label(label)
        .focusable(true)
        .grow(1.0)
        .flex_basis(0.0)
        .min_w(0.0)
        .min_h(38.0)
        .px(10.0)
        .py(6.0)
        .center()
        .radius(radius::MD)
        .fill(fill)
        .press_scale(0.97)
        .on_press(move |screen: &mut Screen| screen.choose_start(starting))
        .child(words)
}

/// Whose relay the new account uses, and what that relay learns. It is shown before the account exists.
pub fn relay_note(screen: &Screen, theme: &Theme) -> El {
    let inviter = screen.contact_name.text.trim();
    let whose = if inviter.is_empty() {
        tr!("start.relay-of-inviter").to_owned()
    } else {
        tr!("start.relay-of", name = inviter)
    };
    note(whose, theme).key("relay-note")
}
