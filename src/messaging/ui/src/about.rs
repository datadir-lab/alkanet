// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Everything about one contact that is no conversation.

use crate::chats::Chat;
use crate::parts::{heading, note, quiet_button, section, warning};
use crate::screen::{Panel, Screen};
use crate::{calling, checking, faces, fading, introducing, sorting, telling, tr};
use alkanet_messaging_core::Standing;
use alkanet_routes_core::Mode;
use rune::tok::Theme;
use rune::{El, col, row};

impl Screen {
    /// More protection applies at once. Less of it needs a confirmation first, see [`Panel::Direct`].
    pub(crate) fn set_mode(&mut self, mode: Mode) {
        let Some(with) = self.open else {
            return;
        };
        let changed = self.attempt(|backend| backend.set_mode(with, mode));
        if changed.is_some() {
            self.refresh();
            self.show(Panel::Chat);
        }
    }

    fn set_receipts(&mut self, allowed: bool) {
        let Some(with) = self.open else {
            return;
        };
        self.attempt(|backend| backend.set_receipts(with, allowed));
        self.refresh();
    }
}

pub fn view(area: El, screen: &Screen, chat: &Chat, theme: &Theme) -> El {
    let claimed = if chat.claimed.is_empty() {
        tr!("about.unnamed").to_owned()
    } else {
        tr!("about.claimed", name = chat.claimed)
    };
    let names = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(3.0)
        .child(heading(chat.name.clone(), theme))
        .child(note(claimed, theme));
    let who = row()
        .w_full()
        .gap(16.0)
        .center_y()
        .child(screen.face_of(chat, 64.0))
        .child(names);
    let introduce = quiet_button("introduce", tr!("introduce.button"), theme);
    let introduce = introduce.on_press(|screen: &mut Screen| screen.show(Panel::Introduce));
    let delete = quiet_button("delete", tr!("about.delete"), theme);
    let delete = delete.on_press(|screen: &mut Screen| screen.show(Panel::Delete));
    area.child(who)
        .child(safety(screen, chat, theme))
        .child(connection(chat, theme))
        .child(calling::switch(chat, theme))
        .child(telling::tell(screen, chat, theme))
        .child(faces::give(screen, chat, theme))
        .child(receipts(chat, theme))
        .child(fading::view(chat, theme))
        .child(sorting::view(chat, theme))
        .child(row().gap(8.0).child(introduce).child(delete))
}

/// Who this is, as far as we know.
fn safety(screen: &Screen, chat: &Chat, theme: &Theme) -> El {
    let name = &chat.name;
    let area = section(tr!("about.safety"), theme);
    let area = match chat.standing {
        Standing::Blocked => area.child(warning(tr!("chat.blocked", name = name))),
        Standing::Confirmed => area,
        _ if chat.asked => area.child(note(tr!("public.waiting", name = name), theme)),
        _ => area.child(note(tr!("chat.unconfirmed", name = name), theme)),
    };
    let area = introducing::origin(area, screen, chat, theme);
    // Who introduced someone says the same, and more.
    let is_new = chat.introduced_by.is_some() && chat.checked.is_none();
    let area = match checking::state(chat).filter(|_| !is_new) {
        Some(state) => area.child(note(state, theme)),
        None => area,
    };
    let check = quiet_button("check", tr!("chat.check"), theme).on_press(Screen::start_check);
    area.child(row().child(check))
}

/// How messages travel, and what that shows to others.
fn connection(chat: &Chat, theme: &Theme) -> El {
    let (explanation, change) = match chat.mode {
        Mode::Fast => (
            tr!("chat.route.fast"),
            quiet_button("mode", tr!("chat.use-tor"), theme)
                .on_press(|screen: &mut Screen| screen.set_mode(Mode::Private)),
        ),
        Mode::Private => (
            tr!("chat.route.private"),
            quiet_button("mode", tr!("chat.leave-tor"), theme)
                .on_press(|screen: &mut Screen| screen.show(Panel::Direct)),
        ),
    };
    section(tr!("about.connection"), theme)
        .child(note(explanation, theme).key("route"))
        .child(row().child(change))
}

fn receipts(chat: &Chat, theme: &Theme) -> El {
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
    section(tr!("about.receipts"), theme)
        .child(note(explanation, theme))
        .child(row().child(change))
}
