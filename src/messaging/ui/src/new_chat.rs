// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Starting a chat: inviting someone, or using an invite.

use crate::parts::{accent, heading, note};
use crate::screen::{Panel, Screen};
use crate::signs::{INVITE, NEXT, PASTE, SENT, sign};
use crate::{invites, searching, tr};
use rune::tok::{Theme, radius, type_};
use rune::{Color, El, Icon, col, row, text};

pub fn view(area: El, screen: &Screen, theme: &Theme) -> El {
    let title = if screen.chats.is_empty() {
        tr!("new.first")
    } else {
        tr!("new.title")
    };
    let invite = choice(
        "invite",
        &INVITE,
        [tr!("new.invite"), tr!("new.invite.text")],
        theme,
    );
    let accept = choice(
        "use-invite",
        &PASTE,
        [tr!("new.use"), tr!("new.use.text")],
        theme,
    );
    let practise = choice(
        "practise",
        &SENT,
        [tr!("new.practise"), tr!("new.practise.text")],
        theme,
    );
    let area = area
        .child(heading(title, theme))
        .child(invite.on_press(|screen: &mut Screen| screen.show(Panel::Invite)))
        .child(accept.on_press(Screen::open_use_invite))
        .child(practise.on_press(|screen: &mut Screen| screen.practise(false)));
    let area = if screen.wanted.is_empty() {
        area
    } else {
        area.child(searching::list(screen, theme))
    };
    if screen.invites.is_empty() {
        return area;
    }
    area.child(note(tr!("invite.unused"), theme))
        .child(invites::unused(screen, theme))
}

/// A large button with a sign, and what happens.
fn choice(
    key: &'static str,
    which: &'static Icon,
    [label, explanation]: [&'static str; 2],
    theme: &Theme,
) -> El {
    let circle = row()
        .w(40.0)
        .h(40.0)
        .center()
        .radius(20.0)
        .fill(accent())
        .child(sign(which, 20.0, Color::WHITE));
    let words = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(3.0)
        .child(text(label).font(type_::TITLE).color(theme.text))
        .child(note(explanation, theme));
    row()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .w_full()
        .padding(14.0)
        .gap(14.0)
        .center_y()
        .radius(radius::LG)
        .fill(theme.card)
        .press_scale(0.99)
        .child(circle)
        .child(words)
        .child(sign(&NEXT, 16.0, theme.text_secondary))
}
