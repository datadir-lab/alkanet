// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Choosing who knows our name. See ADR-0036.

use crate::fields::field;
use crate::forms::done;
use crate::inputs::Input;
use crate::parts::{button, note, quiet_button};
use crate::screen::{Chat, Panel, Screen};
use crate::tr;
use rune::tok::{Theme, type_};
use rune::{El, ScrollSpec, TextEdit, Tx, col, row, text};

impl Screen {
    fn me(&self) -> TextEdit {
        let name = self.backend.as_ref().map(|backend| backend.me());
        TextEdit::new(name.unwrap_or_default())
    }

    pub(crate) fn open_me(&mut self) {
        self.name = self.me();
        self.show(Panel::Me);
    }

    /// Our own name is filled in, but nothing is sent before the person presses the button.
    pub(crate) fn open_about(&mut self) {
        self.own_name = self.me();
        self.show(Panel::About);
    }

    fn rename(&mut self, tx: &mut Tx) {
        if !self.are_complete(&[Input::Name], tx) {
            return;
        }
        let name = self.name.text.trim().to_owned();
        if let Some(backend) = &mut self.backend {
            backend.rename(&name);
        }
        self.show(Panel::Chat);
    }

    fn tell(&mut self, name: &str) {
        let Some(with) = self.open else {
            return;
        };
        let told = self.attempt(|backend| backend.tell_name(with, name));
        if told.is_some() {
            self.problem = None;
            self.refresh();
        }
    }
}

/// Our own name, and what each contact knows.
pub fn me(area: El, screen: &Screen, theme: &Theme) -> El {
    let save = button("rename", tr!("button.save")).on_press(Screen::rename);
    let cancel = done(tr!("button.cancel"), theme);
    let mut contacts = col().key("who-knows").w_full().gap(6.0);
    for chat in &screen.chats {
        contacts = contacts.child(note(knows(chat), theme));
    }
    let title = text(tr!("me.title")).font(type_::TITLE).color(theme.text);
    area.child(title)
        .child(note(tr!("me.text"), theme))
        .child(field(screen, Input::Name, theme))
        .child(row().gap(8.0).child(save).child(cancel))
        .child(contacts.scroll(ScrollSpec::default()).grow(1.0).min_h(0.0))
}

fn knows(chat: &Chat) -> String {
    let name = &chat.name;
    match chat.told.as_deref() {
        None => tr!("told.unknown", name = name),
        Some("") => tr!("told.none", name = name),
        Some(told) => tr!("told.name", name = name, told = told),
    }
}

/// What the open contact knows, and how to change it.
pub fn tell(area: El, screen: &Screen, chat: &Chat, theme: &Theme) -> El {
    let tell = quiet_button("tell-name", tr!("told.tell"), theme);
    let tell = tell.on_press(|screen: &mut Screen| {
        let name = screen.own_name.text.trim().to_owned();
        screen.tell(&name);
    });
    let buttons = row().gap(8.0).child(tell);
    let buttons = if chat.told.as_deref() == Some("") {
        buttons
    } else {
        let hide = quiet_button("hide-name", tr!("told.hide"), theme);
        buttons.child(hide.on_press(|screen: &mut Screen| screen.tell("")))
    };
    area.child(note(knows(chat), theme).key("knows"))
        .child(field(screen, Input::Own, theme))
        .child(buttons)
}
