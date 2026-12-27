// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Everything about one contact that is no conversation.

use crate::forms::done;
use crate::parts::{note, quiet_button};
use crate::screen::{Chat, Panel, Screen};
use rune::tok::{Theme, type_};
use rune::{El, row, text};

impl Screen {
    fn set_receipts(&mut self, allowed: bool) {
        let Some(with) = self.open else {
            return;
        };
        self.attempt(|backend| backend.set_receipts(with, allowed));
        self.refresh();
    }
}

pub fn view(area: El, chat: &Chat, theme: &Theme) -> El {
    let name = &chat.name;
    let title = text(name.clone()).font(type_::TITLE).color(theme.text);
    let claimed = if chat.claimed.is_empty() {
        "They did not say what they call themselves.".to_owned()
    } else {
        format!("They call themselves: {}", chat.claimed)
    };
    let delete = quiet_button("delete", "Delete chat", theme);
    let delete = delete.on_press(|screen: &mut Screen| screen.show(Panel::Delete));
    let area = area.child(title).child(note(claimed, theme));
    receipts(area, chat, theme).child(row().gap(8.0).child(delete).child(done("Back", theme)))
}

fn receipts(area: El, chat: &Chat, theme: &Theme) -> El {
    let name = &chat.name;
    let (explanation, label) = if chat.receipts {
        (
            format!(
                "{name} is told when messages have arrived, some minutes later. This shows roughly when this device \
                 is on."
            ),
            "Stop telling them",
        )
    } else {
        (
            format!(
                "{name} is not told whether messages have arrived, and does not know that you chose this."
            ),
            "Tell them",
        )
    };
    let allowed = !chat.receipts;
    let change = quiet_button("receipts", label, theme);
    let change = change.on_press(move |screen: &mut Screen| screen.set_receipts(allowed));
    area.child(note(explanation, theme))
        .child(row().child(change))
}
