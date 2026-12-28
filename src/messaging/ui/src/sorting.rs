// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Keeps the chats in order: pinned, muted, archived, and marked for later. See ADR-0044.

use crate::chats::Chat;
use crate::parts::{note, quiet_button, section};
use crate::screen::{Panel, Screen};
use crate::tr;
use alkanet_messaging_core::Label;
use rune::tok::Theme;
use rune::{El, Tx, col, row};

impl Screen {
    fn label(&mut self, label: Label, on: bool) {
        let Some(with) = self.open else {
            return;
        };
        let labelled = self.attempt(|backend| backend.label(with, label, on));
        self.refresh();
        // If the chat stayed open, we would look at it at once.
        if labelled.is_some() && label == Label::Unread {
            self.show(Panel::Away);
        }
    }
}

/// The part of a contact's page that is about our list of chats.
pub fn view(chat: &Chat, theme: &Theme) -> El {
    let toggle = |key, label, [start, stop]: [&'static str; 2]| {
        let on = !chat.labels.has(label);
        let words = if on { start } else { stop };
        let button = quiet_button(key, words, theme);
        button.on_press(move |screen: &mut Screen| screen.label(label, on))
    };
    let pin = toggle("pin", Label::Pinned, [tr!("sort.pin"), tr!("sort.unpin")]);
    let mute = toggle("mute", Label::Muted, [tr!("sort.mute"), tr!("sort.unmute")]);
    let archive = [tr!("sort.archive"), tr!("sort.unarchive")];
    let archive = toggle("archive", Label::Archived, archive);
    let later = quiet_button("mark-unread", tr!("sort.unread"), theme);
    let later = later.on_press(|screen: &mut Screen| screen.label(Label::Unread, true));
    let with = chat.with;
    let find = quiet_button("find-here", tr!("find.here"), theme);
    let find = find.on_press(move |screen: &mut Screen, tx: &mut Tx| screen.find(Some(with), tx));
    let buttons = col()
        .gap(8.0)
        .child(row().gap(8.0).child(pin).child(mute).child(archive))
        .child(row().gap(8.0).child(later).child(find));
    section(tr!("sort.title"), theme)
        .child(note(tr!("sort.private"), theme))
        .child(buttons)
}
