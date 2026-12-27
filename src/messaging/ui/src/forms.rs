// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What replaces a conversation for a moment: numbers to compare, and questions.

use crate::parts::{button, note, quiet_button};
use crate::screen::{Chat, Panel, Screen};
use alkanet_routes_core::Mode;
use rune::tok::{Theme, type_};
use rune::{El, row, text};

pub fn safety(area: El, number: &str, chat: &Chat, theme: &Theme) -> El {
    let digits = number
        .as_bytes()
        .chunks(5)
        .map(String::from_utf8_lossy)
        .collect::<Vec<_>>();
    let explanation = format!(
        "Compare these numbers with {}, best in person. If they are the same on both devices, nobody is in \
         between. Numbers sent in this chat prove nothing, and a voice in a call can be imitated.",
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

pub fn done(label: &'static str, theme: &Theme) -> El {
    quiet_button("done", label, theme).on_press(|screen: &mut Screen| screen.show(Panel::Chat))
}
