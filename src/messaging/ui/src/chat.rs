// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The main area: a conversation, or one of the forms.

use crate::parts::{accent, button, field, note, problem, quiet_button, warning};
use crate::screen::{Chat, Panel, Screen};
use alkanet_messaging_core::{Message, Standing, State};
use rune::tok::{Theme, radius, type_};
use rune::{Color, El, ScrollSpec, col, row, spacer, text, text_input};

pub fn view(screen: &Screen, theme: &Theme) -> El {
    let area = col().grow(1.0).h_full().min_w(0.0).padding(16.0).gap(12.0);
    let area = match (&screen.panel, screen.open_chat()) {
        (Panel::NewInvite(invite), _) => new_invite(area, invite, theme),
        (Panel::UseInvite, _) => use_invite(area, screen, theme),
        (Panel::Safety(number), Some(chat)) => safety(area, number, chat, theme),
        (Panel::Delete, Some(chat)) => delete(area, chat, theme),
        (_, Some(chat)) => conversation(area, chat, theme),
        (_, None) => area.child(note(
            "Invite someone, or use an invite that you were sent.",
            theme,
        )),
    };
    let area = match problem(screen) {
        Some(problem) => area.child(problem),
        None => area,
    };
    let writable = |chat: &Chat| chat.standing != Standing::Blocked;
    if screen.panel == Panel::Chat && screen.open_chat().is_some_and(writable) {
        area.child(composer(screen, theme))
    } else {
        area
    }
}

fn conversation(area: El, chat: &Chat, theme: &Theme) -> El {
    let compare = quiet_button("compare", "Compare safety number", theme);
    let delete = quiet_button("delete", "Delete chat", theme)
        .on_press(|screen: &mut Screen| screen.show(Panel::Delete));
    let header = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(
            text(chat.name.clone())
                .key("open-name")
                .font(type_::TITLE)
                .color(theme.text)
                .grow(1.0)
                .min_w(0.0)
                .max_lines(1),
        )
        .child(compare.on_press(Screen::compare))
        .child(delete);
    let mut messages = col().key("messages").w_full().gap(6.0);
    for (index, message) in chat.messages.iter().enumerate() {
        messages = messages.child(bubble(index, message, theme));
    }
    let area = area.child(header).child(
        note(
            "Encrypted. Direct connection: relays see your IP address.",
            theme,
        )
        .key("mode"),
    );
    let area = match standing(chat) {
        Some(explanation) if chat.standing == Standing::Blocked => {
            area.child(warning(explanation).key("standing"))
        }
        Some(explanation) => area.child(note(explanation, theme).key("standing")),
        None => area,
    };
    let area = area.child(
        messages
            .scroll(ScrollSpec::stick_bottom())
            .grow(1.0)
            .min_h(0.0),
    );
    if chat.unreadable == 0 {
        return area;
    }
    let count = chat.unreadable;
    area.child(note(format!("{count} messages could not be opened."), theme).key("unreadable"))
}

/// What to tell a person before they trust the other side, if anything.
fn standing(chat: &Chat) -> Option<String> {
    let name = &chat.name;
    match chat.standing {
        Standing::Confirmed => None,
        Standing::Unconfirmed => Some(format!(
            "{name} has not answered yet. You can write already, and compare safety numbers afterwards."
        )),
        Standing::Blocked => Some(format!(
            "Blocked. The account of {name} contradicts itself, so someone else may have its keys. Nothing \
             is sent. Ask {name} in person or in a call, then delete this chat and start a new one."
        )),
    }
}

fn bubble(index: usize, message: &Message, theme: &Theme) -> El {
    let received = message.state == State::Received;
    let color = if received { theme.card } else { accent() };
    let content = text(message.text.clone())
        .font(type_::BODY.lh(19.0))
        .color(if received { theme.text } else { Color::WHITE })
        .wrap()
        .selectable(true);
    let bubble = col()
        .px(12.0)
        .py(8.0)
        .radius(radius::LG)
        .fill(color)
        .max_w(460.0)
        .child(content);
    let line = row()
        .key(format!("message-{index}"))
        .w_full()
        .gap(8.0)
        .center_y();
    if received {
        return line.child(bubble).child(spacer());
    }
    let state = text(describe(message.state))
        .font(type_::SECTION)
        .color(theme.text_secondary);
    line.child(spacer()).child(state).child(bubble)
}

const fn describe(state: State) -> &'static str {
    match state {
        State::Waiting => "waiting",
        State::Sent => "sent",
        State::Delivered => "delivered",
        State::Failed => "not delivered",
        State::Received => "",
    }
}

fn composer(screen: &Screen, theme: &Theme) -> El {
    let input = text_input(&screen.draft, type_::BODY.lh(20.0))
        .key("draft")
        .label("Message")
        .grow(1.0)
        .color(theme.text)
        .placeholder("Message", theme.text_secondary)
        .on_edit(|screen: &mut Screen| &mut screen.draft)
        .on_submit(|screen: &mut Screen, _| screen.send());
    let input = row()
        .grow(1.0)
        .min_h(40.0)
        .px(12.0)
        .py(9.0)
        .radius(radius::LG)
        .fill(theme.card)
        .border(1.0, theme.card_border)
        .child(input);
    let send = button("send", "Send").on_press(Screen::send);
    row().w_full().gap(8.0).center_y().child(input).child(send)
}

fn new_invite(area: El, invite: &str, theme: &Theme) -> El {
    let copy = invite.to_owned();
    area.child(text("Your invite is copied").font(type_::TITLE).color(theme.text))
        .child(note(
            "Send it to one person, over a channel you trust. It works once, for whoever uses it first. \
             Compare safety numbers afterwards to be sure it was them.",
            theme,
        ))
        .child(
            text(invite.to_owned())
                .key("invite-text")
                .font(type_::SECTION)
                .color(theme.text_secondary)
                .w_full()
                .wrap_anywhere()
                // It has thousands of characters, which would push the buttons out of the window.
                .max_lines(3)
                .selectable(true),
        )
        .child(
            row()
                .gap(8.0)
                .child(quiet_button("copy", "Copy again", theme).on_press(
                    move |_: &mut Screen, tx: &mut rune::Tx| tx.copy(copy.clone()),
                ))
                .child(done("Done", theme)),
        )
}

fn use_invite(area: El, screen: &Screen, theme: &Theme) -> El {
    let name = field(
        "contact-name",
        "What you call this person",
        &screen.contact_name,
        theme,
        |s| &mut s.contact_name,
    );
    let invite = field(
        "invite-field",
        "Paste the invite",
        &screen.invite,
        theme,
        |s| &mut s.invite,
    );
    let add = button("add", "Add contact").on_press(Screen::use_invite);
    area.child(text("Use an invite").font(type_::TITLE).color(theme.text))
        .child(name)
        .child(invite)
        .child(row().gap(8.0).child(add).child(done("Cancel", theme)))
}

fn safety(area: El, number: &str, chat: &Chat, theme: &Theme) -> El {
    let digits = number
        .as_bytes()
        .chunks(5)
        .map(String::from_utf8_lossy)
        .collect::<Vec<_>>();
    let explanation = format!(
        "Compare these numbers with {}, in person or in a call where you know the voice. If they are \
         the same on both devices, nobody is in between.",
        chat.name
    );
    area.child(text("Safety number").font(type_::TITLE).color(theme.text))
        .child(note(explanation, theme))
        .child(
            text(digits.join("  "))
                .key("safety-number")
                .font(type_::TITLE.lh(24.0))
                .color(theme.text)
                .w_full()
                .wrap(),
        )
        .child(row().child(done("Done", theme)))
}

fn delete(area: El, chat: &Chat, theme: &Theme) -> El {
    let explanation = format!(
        "This deletes {} and all messages from this device, together with the keys that could decrypt \
         them. It cannot be undone. {} is not told, and keeps their copy.",
        chat.name, chat.name
    );
    let confirm = button("confirm-delete", "Delete for good").on_press(Screen::delete);
    area.child(
        text("Delete this chat?")
            .font(type_::TITLE)
            .color(theme.text),
    )
    .child(note(explanation, theme))
    .child(row().gap(8.0).child(confirm).child(done("Cancel", theme)))
}

fn done(label: &'static str, theme: &Theme) -> El {
    quiet_button("done", label, theme).on_press(|screen: &mut Screen| screen.show(Panel::Chat))
}
