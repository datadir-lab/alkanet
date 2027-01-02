// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Our public address: opening it, sharing it, and giving it up. See ADR-0038.

use crate::chat_id::Account;
use crate::fields::field;
use crate::forms::done;
use crate::inputs::Input;
use crate::parts::{button, heading, note, quiet_button, section, warning};
use crate::screen::{Panel, Screen};
use crate::tr;
use rune::tok::{Theme, type_};
use rune::{El, TextEdit, Tx, row, text};

/// Our public address, and how it is doing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Public {
    pub address: String,
    pub visible: Visible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Visible {
    /// The relay does not show it yet.
    Soon,
    Now,
    /// The relay is too old for public addresses.
    Never,
    /// Our account changed so often that its card no longer fits on a relay.
    TooLarge,
}

impl Screen {
    fn open_public(&mut self) {
        self.public_name = self.name_in(Account::Public);
        let relay = self.backend.as_ref().map(|backend| backend.relay());
        self.relay = TextEdit::new(relay.unwrap_or_default());
        self.show(Panel::Public);
    }

    fn make_public(&mut self, tx: &mut Tx) {
        if !self.are_complete(&[Input::Relay], tx) {
            return;
        }
        let [name, relay] =
            [Input::PublicName, Input::Relay].map(|input| self.text(input).text.trim().to_owned());
        let opened = self.attempt(|backend| backend.open_public(&name, &relay));
        if opened.is_some() {
            self.refresh();
            self.show(Panel::Public);
        }
    }

    fn give_up_public(&mut self) {
        if let Some(backend) = &mut self.backend {
            backend.close_public();
        }
        self.refresh();
        self.open_public();
    }
}

/// The way there, next to our own name.
pub fn summary(screen: &Screen, theme: &Theme) -> El {
    let (state, label) = match &screen.public {
        Some(public) => (state(public.visible), tr!("public.look")),
        None => (tr!("public.none"), tr!("public.more")),
    };
    let open = quiet_button("public", label, theme).on_press(Screen::open_public);
    section(tr!("public.title"), theme)
        .child(note(state, theme))
        .child(row().child(open))
}

const fn is_trouble(visible: Visible) -> bool {
    matches!(visible, Visible::Never | Visible::TooLarge)
}

fn state(visible: Visible) -> &'static str {
    match visible {
        Visible::Soon => tr!("public.soon"),
        Visible::Now => tr!("public.now"),
        Visible::Never => tr!("public.never"),
        Visible::TooLarge => tr!("public.too-large"),
    }
}

pub fn view(area: El, screen: &Screen, theme: &Theme) -> El {
    match &screen.public {
        Some(public) => address(area, public, theme),
        None => question(area, screen, theme),
    }
}

/// What a public address means, before there is one.
fn question(area: El, screen: &Screen, theme: &Theme) -> El {
    let open = button("open-public", tr!("public.open")).on_press(Screen::make_public);
    area.child(heading(tr!("public.title"), theme))
        .child(note(tr!("public.text"), theme))
        .child(note(tr!("public.separate"), theme))
        .child(field(screen, Input::PublicName, theme))
        .child(field(screen, Input::Relay, theme))
        .child(row().child(open))
}

fn address(area: El, public: &Public, theme: &Theme) -> El {
    let copied = public.address.clone();
    let copy = button("copy-public", tr!("public.copy"))
        .on_press(move |_: &mut Screen, tx: &mut Tx| tx.copy(copied.clone()));
    let replace = quiet_button("replace-public", tr!("public.replace"), theme)
        .on_press(|screen: &mut Screen| screen.show(Panel::Replace));
    let give_up = quiet_button("give-up-public", tr!("public.give-up"), theme)
        .on_press(|screen: &mut Screen| screen.show(Panel::GiveUp));
    let state = if is_trouble(public.visible) {
        warning(state(public.visible).to_owned())
    } else {
        note(state(public.visible), theme)
    };
    area.child(heading(tr!("public.title"), theme))
        .child(state.key("public-state"))
        .child(
            text(public.address.clone())
                .key("public-text")
                .font(type_::BODY.lh(19.0))
                .color(theme.text)
                .w_full()
                .wrap_anywhere()
                .selectable(true),
        )
        .child(row().gap(8.0).child(copy).child(replace).child(give_up))
        .child(note(tr!("public.separate"), theme))
}

pub fn replace(area: El, theme: &Theme) -> El {
    let confirm = button("confirm-replace", tr!("public.replace")).on_press(Screen::make_public);
    let texts = [tr!("public.replace.title"), tr!("public.replace.text")];
    confirmation(area, texts, confirm, theme)
}

pub fn give_up(area: El, theme: &Theme) -> El {
    let confirm = button("confirm-give-up", tr!("public.give-up")).on_press(Screen::give_up_public);
    let texts = [tr!("public.give-up.title"), tr!("public.give-up.text")];
    confirmation(area, texts, confirm, theme)
}

fn confirmation(area: El, [title, text]: [&'static str; 2], confirm: El, theme: &Theme) -> El {
    area.child(heading(title, theme))
        .child(note(text, theme))
        .child(
            row()
                .gap(8.0)
                .child(confirm)
                .child(done(tr!("button.cancel"), theme)),
        )
}
