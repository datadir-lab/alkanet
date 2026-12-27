// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The list of contacts.

use crate::parts::quiet_button;
use crate::screen::{Chat, Panel, Screen};
use crate::tr;
use alkanet_messaging_core::Standing;
use rune::tok::{Theme, radius, type_};
use rune::{Color, El, ScrollSpec, col, row, text};

pub fn view(screen: &Screen, theme: &Theme) -> El {
    let mut contacts = col().key("contacts").w_full().gap(2.0);
    for (index, chat) in screen.chats.iter().enumerate() {
        contacts = contacts.child(contact(index, chat, screen.open == Some(chat.with), theme));
    }
    let invite = quiet_button("invite", tr!("side.invite"), theme)
        .on_press(|screen: &mut Screen| screen.show(Panel::Invite));
    let accept =
        quiet_button("use-invite", tr!("side.use-invite"), theme).on_press(Screen::open_use_invite);
    let me = quiet_button("me", tr!("side.me"), theme).on_press(Screen::open_me);
    col()
        .w(220.0)
        .h_full()
        .padding(12.0)
        .gap(8.0)
        .fill(theme.card)
        .child(text(tr!("app.name")).font(type_::TITLE).color(theme.text))
        .child(contacts.scroll(ScrollSpec::default()).grow(1.0).min_h(0.0))
        .child(invite.w_full())
        .child(accept.w_full())
        .child(me.w_full())
}

fn contact(index: usize, chat: &Chat, open: bool, theme: &Theme) -> El {
    let with = chat.with;
    let last = chat.messages.last();
    let last = match chat.standing {
        Standing::Requested => tr!("side.request"),
        _ => last.map_or("", |message| message.text.as_str()),
    };
    let last = last.lines().next().unwrap_or_default().to_owned();
    row()
        .key(format!("contact-{index}"))
        .role("button")
        .label(chat.name.clone())
        .focusable(true)
        .w_full()
        .padding(8.0)
        .radius(radius::MD)
        .fill(if open {
            theme.control_off
        } else {
            Color::TRANSPARENT
        })
        .on_press(move |screen: &mut Screen| screen.show_chat(with))
        .child(
            col()
                .gap(2.0)
                .w_full()
                .child(text(chat.name.clone()).font(type_::LABEL).color(theme.text))
                .child(
                    text(last)
                        .font(type_::BODY)
                        .color(theme.text_secondary)
                        .w_full()
                        .max_lines(1),
                ),
        )
}
