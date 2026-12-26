// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What replaces a conversation for a moment: invites, numbers to compare, and questions.

use crate::parts::{button, field, note, quiet_button};
use crate::screen::{Chat, Panel, Screen};
use alkanet_routes_core::Mode;
use rune::tok::{Theme, type_};
use rune::{El, row, text};

pub fn new_invite(area: El, invite: &str, theme: &Theme) -> El {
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

pub fn use_invite(area: El, screen: &Screen, theme: &Theme) -> El {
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

pub fn safety(area: El, number: &str, chat: &Chat, theme: &Theme) -> El {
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

pub fn delete(area: El, chat: &Chat, theme: &Theme) -> El {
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

pub fn direct(area: El, chat: &Chat, theme: &Theme) -> El {
    let explanation = format!(
        "Your relay and the relay of {}, and whoever can watch them, will then see your IP address. It can \
         show where you are. What you write stays encrypted. Messages that already wait keep waiting for Tor.",
        chat.name
    );
    let confirm = button("confirm-direct", "Connect directly")
        .on_press(|screen: &mut Screen| screen.set_mode(Mode::Fast));
    area.child(
        text("Leave Tor for this chat?")
            .font(type_::TITLE)
            .color(theme.text),
    )
    .child(note(explanation, theme))
    .child(row().gap(8.0).child(confirm).child(done("Cancel", theme)))
}

fn done(label: &'static str, theme: &Theme) -> El {
    quiet_button("done", label, theme).on_press(|screen: &mut Screen| screen.show(Panel::Chat))
}
