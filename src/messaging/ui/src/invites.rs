// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Making invites, using them, and agreeing to whoever used one. See ADR-0030.

use crate::chat_id::Account;
use crate::chats::Chat;
use crate::fields::field;
use crate::forms::done;
use crate::inputs::Input;
use crate::introducing;
use crate::parts::{button, heading, note, quiet_button, warning};
use crate::screen::{Panel, Screen};
use crate::{tr, tr_count};
use alkanet_envelope_core::Address;
use alkanet_messaging_core::{Doubt, Names};
use rune::tok::{Theme, type_};
use rune::{El, TextEdit, Tx, col, row, text};

/// How public addresses begin.
const PUBLIC: &str = "alkanet-public:";

/// An invite that nobody has used yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unused {
    pub address: Address,
    /// Who it is for.
    pub name: String,
    /// How many days it still works, rounded up.
    pub days: u64,
    /// Someone sent something else than a request, so it does not work any more.
    pub spoiled: bool,
}

impl Screen {
    pub(crate) fn make_invite(&mut self, tx: &mut Tx) {
        if !self.are_complete(&[Input::Guest], tx) {
            return;
        }
        let name = self.guest_name.text.trim().to_owned();
        if let Some(invite) = self.attempt(|backend| backend.invite(&name)) {
            tx.copy(invite.clone());
            self.guest_name = TextEdit::default();
            self.refresh();
            self.show(Panel::NewInvite(invite));
        }
    }

    fn withdraw(&mut self, invite: Address) {
        if self.attempt(|backend| backend.withdraw(invite)).is_some() {
            self.problem = None;
        }
        self.refresh();
    }

    /// Our own name is filled in, so that telling it or not is a choice that people see.
    pub(crate) fn open_use_invite(&mut self) {
        self.own_name = self.name_in(Account::Private);
        self.show(Panel::UseInvite);
    }

    pub(crate) fn use_invite(&mut self, tx: &mut Tx) {
        if !self.are_complete(&[Input::Invite, Input::Contact], tx) {
            return;
        }
        let names = Names {
            theirs: self.contact_name.text.trim(),
            ours: self.own_name.text.trim(),
        };
        let Some(backend) = &mut self.backend else {
            return;
        };
        let pasted = self.invite.text.trim();
        let used = if pasted.starts_with(PUBLIC) {
            backend.ask(names, pasted).map(|()| None)
        } else {
            backend.accept(names, pasted).map(Some)
        };
        match used {
            Ok(with) => {
                self.contact_name = TextEdit::default();
                self.invite = TextEdit::default();
                self.refresh();
                match with {
                    Some(with) => self.show_chat(with),
                    // They become a contact as soon as we find them.
                    None => self.show(Panel::New),
                }
            }
            Err(problem) => self.refuse(Input::Invite, problem, tx),
        }
    }

    fn allow(&mut self, tx: &mut Tx) {
        let Some(chat) = self.open_chat() else {
            return;
        };
        let (with, needs_name) = (chat.with, chat.name.is_empty());
        if needs_name && !self.are_complete(&[Input::Contact], tx) {
            return;
        }
        let name = self.contact_name.text.trim().to_owned();
        let name = needs_name.then_some(name.as_str());
        if self.attempt(|backend| backend.allow(with, name)).is_some() {
            self.contact_name = TextEdit::default();
            self.refresh();
            self.show_chat(with);
        }
    }
}

pub fn invite(area: El, screen: &Screen, theme: &Theme) -> El {
    let make = button("make-invite", tr!("invite.button")).on_press(Screen::make_invite);
    area.child(heading(tr!("invite.title"), theme))
        .child(note(tr!("invite.text"), theme))
        .child(field(screen, Input::Guest, theme))
        .child(row().child(make))
}

/// The invites that nobody has used yet.
pub fn unused(screen: &Screen, theme: &Theme) -> El {
    let mut unused = col().key("unused").w_full().gap(6.0);
    for (index, invite) in screen.invites.iter().enumerate() {
        unused = unused.child(unused_invite(index, invite, theme));
    }
    unused
}

fn unused_invite(index: usize, invite: &Unused, theme: &Theme) -> El {
    let address = invite.address;
    let left = match invite.days {
        _ if invite.spoiled => tr!("invite.spoiled", name = invite.name),
        0 => tr!("invite.ends", name = invite.name),
        days => tr_count!("invite.days", days, name = invite.name),
    };
    let withdraw =
        quiet_button("withdraw", tr!("invite.withdraw"), theme).key(format!("withdraw-{index}"));
    row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(note(left, theme).grow(1.0).min_w(0.0))
        .child(withdraw.on_press(move |screen: &mut Screen| screen.withdraw(address)))
}

pub fn new_invite(area: El, invite: &str, theme: &Theme) -> El {
    let copy = invite.to_owned();
    area.child(heading(tr!("new-invite.title"), theme))
        .child(note(tr!("new-invite.text"), theme))
        .child(
            text(invite.to_owned())
                .key("invite-text")
                .font(type_::SECTION)
                .color(theme.text_secondary)
                .w_full()
                .wrap_anywhere()
                // It has thousands of characters, which would push the buttons out of the window.
                .max_lines(3)
                .selectable(true),
        )
        .child(
            row()
                .gap(8.0)
                .child(
                    quiet_button("copy", tr!("new-invite.copy"), theme)
                        .on_press(move |_: &mut Screen, tx: &mut Tx| tx.copy(copy.clone())),
                )
                .child(done(tr!("button.done"), theme)),
        )
}

pub fn use_invite(area: El, screen: &Screen, theme: &Theme) -> El {
    let add = button("add", tr!("use-invite.button")).on_press(Screen::use_invite);
    area.child(heading(tr!("use-invite.title"), theme))
        .child(field(screen, Input::Invite, theme))
        .child(field(screen, Input::Contact, theme))
        .child(field(screen, Input::Own, theme))
        .child(row().child(add))
}

/// Someone used our invite. What they wrote themselves is hidden at first, because it could be abuse.
pub fn request(area: El, screen: &Screen, chat: &Chat, theme: &Theme) -> El {
    let title = if chat.is_public() {
        tr!("public.request").to_owned()
    } else {
        tr!("request.title", name = chat.name)
    };
    let area = area
        .child(heading(title, theme))
        .child(note(request_text(chat), theme));
    let area = introducing::origin(area, screen, chat, theme);
    let area = match doubt(chat) {
        Some(doubt) => area.child(warning(doubt).key("doubt")),
        None => area,
    };
    let area = if chat.claimed.is_empty() {
        area.child(note(tr!("request.unnamed"), theme))
    } else if screen.revealed == Some(chat.with) {
        let claimed = tr!("about.claimed", name = chat.claimed);
        area.child(note(claimed, theme).key("claimed"))
    } else {
        let show = quiet_button("reveal", tr!("request.reveal"), theme);
        let with = chat.with;
        let show = show.on_press(move |screen: &mut Screen| screen.revealed = Some(with));
        area.child(row().child(show))
    };
    let area = if chat.name.is_empty() {
        area.child(field(screen, Input::Contact, theme))
    } else {
        area
    };
    let decline = quiet_button("decline", tr!("request.decline"), theme).on_press(Screen::delete);
    let accept = button("allow", tr!("request.accept")).on_press(Screen::allow);
    area.child(row().gap(8.0).child(accept).child(decline))
}

/// Someone whom we met through a contact cannot be asked another way.
fn request_text(chat: &Chat) -> String {
    let name = &chat.name;
    if chat.is_public() {
        tr!("public.request.text").to_owned()
    } else if chat.introduced_by.is_some() {
        tr!("request.introduced", name = name)
    } else {
        tr!("request.text", name = name)
    }
}

/// Why the name of someone could mislead, if it could.
pub fn doubt(chat: &Chat) -> Option<String> {
    Some(match chat.doubts.first()? {
        Doubt::Resembles(other) => tr!("doubt.resembles", name = other),
        Doubt::Official => tr!("doubt.official").to_owned(),
    })
}
