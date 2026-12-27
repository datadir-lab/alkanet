// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Everything about one contact that is no conversation.

use crate::forms::done;
use crate::parts::{note, quiet_button};
use crate::screen::{Chat, Panel, Screen};
use crate::telling;
use crate::tr;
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

pub fn view(area: El, screen: &Screen, chat: &Chat, theme: &Theme) -> El {
    let name = &chat.name;
    let title = text(name.clone()).font(type_::TITLE).color(theme.text);
    let claimed = if chat.claimed.is_empty() {
        tr!("about.unnamed").to_owned()
    } else {
        tr!("about.claimed", name = chat.claimed)
    };
    let delete = quiet_button("delete", tr!("about.delete"), theme);
    let delete = delete.on_press(|screen: &mut Screen| screen.show(Panel::Delete));
    let introduce = quiet_button("introduce", tr!("introduce.button"), theme);
    let introduce = introduce.on_press(|screen: &mut Screen| screen.show(Panel::Introduce));
    let area = area.child(title).child(note(claimed, theme));
    let area = telling::tell(area, screen, chat, theme);
    receipts(area, chat, theme).child(
        row()
            .gap(8.0)
            .child(introduce)
            .child(delete)
            .child(done(tr!("button.back"), theme)),
    )
}

fn receipts(area: El, chat: &Chat, theme: &Theme) -> El {
    let name = &chat.name;
    let (explanation, label) = if chat.receipts {
        (
            tr!("about.receipts.on", name = name),
            tr!("about.receipts.stop"),
        )
    } else {
        (
            tr!("about.receipts.off", name = name),
            tr!("about.receipts.start"),
        )
    };
    let allowed = !chat.receipts;
    let change = quiet_button("receipts", label, theme);
    let change = change.on_press(move |screen: &mut Screen| screen.set_receipts(allowed));
    area.child(note(explanation, theme))
        .child(row().child(change))
}
