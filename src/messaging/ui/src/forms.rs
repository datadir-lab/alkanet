// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What replaces a conversation for a moment: questions before something that cannot be undone.

use crate::chats::Chat;
use crate::parts::{button, heading, note, quiet_button};
use crate::screen::{Panel, Screen};
use crate::tr;
use alkanet_routes_core::Mode;
use rune::tok::Theme;
use rune::{El, row};

pub fn delete(area: El, chat: &Chat, theme: &Theme) -> El {
    let explanation = tr!("delete.text", name = chat.name);
    let confirm = button("confirm-delete", tr!("delete.button")).on_press(Screen::delete);
    area.child(heading(tr!("delete.title"), theme))
        .child(note(explanation, theme))
        .child(
            row()
                .gap(8.0)
                .child(confirm)
                .child(done(tr!("button.cancel"), theme)),
        )
}

pub fn direct(area: El, chat: &Chat, theme: &Theme) -> El {
    let explanation = tr!("direct.text", name = chat.name);
    let confirm = button("confirm-direct", tr!("direct.button"))
        .on_press(|screen: &mut Screen| screen.set_mode(Mode::Fast));
    area.child(heading(tr!("direct.title"), theme))
        .child(note(explanation, theme))
        .child(
            row()
                .gap(8.0)
                .child(confirm)
                .child(done(tr!("button.cancel"), theme)),
        )
}

pub fn done(label: &'static str, theme: &Theme) -> El {
    quiet_button("done", label, theme).on_press(|screen: &mut Screen| screen.show(Panel::Chat))
}
