// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What replaces a conversation for a moment: questions before something that cannot be undone.

use crate::chats::{Block, Chat};
use crate::parts::{button, heading, note, quiet_button};
use crate::screen::{Panel, Screen};
use crate::tr;
use alkanet_routes_core::Mode;
use rune::TextEdit;
use rune::tok::Theme;
use rune::{El, row};

impl Screen {
    /// Unblocks the open chat, after the person confirmed that they asked the contact in another way.
    pub(crate) fn unblock(&mut self) {
        let Some(with) = self.open else {
            return;
        };
        if self.attempt(|backend| backend.unblock(with)).is_some() {
            self.refresh();
            self.show(Panel::Chat);
        }
    }

    /// Deletes the open chat, after the person confirmed it.
    pub(crate) fn delete(&mut self) {
        let Some(with) = self.open else {
            return;
        };
        if self.attempt(|backend| backend.forget(with)).is_some() {
            self.draft = TextEdit::default();
            self.open = None;
            self.refresh();
            self.show(Panel::Chat);
        }
    }
}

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

/// No way to skip the question next time: the warning must not become easy to wave away.
pub fn unblock(area: El, chat: &Chat, theme: &Theme) -> El {
    let explanation = if chat.copies.block == Block::Copy {
        tr!("unblock.copied", name = chat.name).to_string()
    } else {
        tr!("unblock.text", name = chat.name).to_string()
    };
    let confirm = button("confirm-unblock", tr!("unblock.button")).on_press(Screen::unblock);
    area.child(heading(tr!("unblock.title", name = chat.name), theme))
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
