// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Choosing who knows our name. See ADR-0036.

use crate::chat_id::Account;
use crate::chats::Chat;
use crate::fields::field;
use crate::inputs::Input;
use crate::parts::{button, heading, note, quiet_button, section};
use crate::screen::{Panel, Screen};
use crate::{faces, locking, public, relaying, tr};
use rune::tok::Theme;
use rune::{El, TextEdit, Tx, col, row};

impl Screen {
    /// The name in the account of the open chat. The private one must never be offered to people from the public
    /// address.
    pub(crate) fn own_name_here(&self) -> TextEdit {
        let account = self.open.map_or(Account::Private, |chat| chat.account);
        self.name_in(account)
    }

    pub(crate) fn name_in(&self, account: Account) -> TextEdit {
        let name = self.backend.as_ref().map(|backend| backend.name(account));
        TextEdit::new(name.unwrap_or_default())
    }

    pub(crate) fn open_me(&mut self) {
        self.name = self.name_in(Account::Private);
        self.show(Panel::Me);
    }

    /// Our own name is filled in, but nothing is sent before the person presses the button.
    pub(crate) fn open_about(&mut self) {
        self.own_name = self.own_name_here();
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
    let mut contacts = col().key("who-knows").w_full().gap(6.0);
    let private = screen.chats.iter().filter(|chat| !chat.is_public());
    let version = screen
        .backend
        .as_ref()
        .map_or(0, |one| one.picture_version(Account::Private));
    for chat in private {
        let has = faces::has(chat, version);
        contacts = contacts.child(note(format!("{} {has}", knows(chat)), theme));
    }
    let title = row()
        .w_full()
        .gap(16.0)
        .center_y()
        .child(screen.own_face(Account::Private, 64.0))
        .child(heading(tr!("me.title"), theme).grow(1.0).min_w(0.0));
    area.child(title)
        .child(note(tr!("me.text"), theme))
        .child(field(screen, Input::Name, theme))
        .child(row().child(save))
        .child(relaying::summary(screen, theme))
        .child(faces::choose(screen, theme))
        .child(locking::view(screen, theme))
        .child(public::summary(screen, theme))
        .child(contacts)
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
pub fn tell(screen: &Screen, chat: &Chat, theme: &Theme) -> El {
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
    section(tr!("about.names"), theme)
        .child(note(knows(chat), theme).key("knows"))
        .child(field(screen, Input::Own, theme))
        .child(buttons)
}
