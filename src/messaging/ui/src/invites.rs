// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Making invites, using them, and agreeing to whoever used one. See ADR-0030.

use crate::forms::done;
use crate::parts::{button, field, note, quiet_button, warning};
use crate::screen::{Chat, Panel, Screen};
use alkanet_envelope_core::Address;
use alkanet_messaging_core::{Doubt, Names};
use rune::tok::{Theme, type_};
use rune::{El, ScrollSpec, TextEdit, Tx, col, row, text};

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
        let name = self.guest_name.text.trim().to_owned();
        if name.is_empty() {
            self.problem = Some("Please enter who the invite is for.".to_owned());
            return;
        }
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
        let name = self.backend.as_ref().map(|backend| backend.me());
        self.own_name = TextEdit::new(name.unwrap_or_default());
        self.show(Panel::UseInvite);
    }

    pub(crate) fn use_invite(&mut self) {
        let (name, invite) = (self.contact_name.text.trim(), self.invite.text.trim());
        if name.is_empty() || invite.is_empty() {
            self.problem = Some("Please enter a name and paste the invite.".to_owned());
            return;
        }
        let (name, invite) = (name.to_owned(), invite.to_owned());
        let ours = self.own_name.text.trim().to_owned();
        let names = Names {
            theirs: &name,
            ours: &ours,
        };
        if let Some(with) = self.attempt(|backend| backend.accept(names, &invite)) {
            self.contact_name = TextEdit::default();
            self.invite = TextEdit::default();
            self.refresh();
            self.show_chat(with);
        }
    }

    fn allow(&mut self) {
        let Some(with) = self.open else {
            return;
        };
        if self.attempt(|backend| backend.allow(with)).is_some() {
            self.refresh();
            self.show_chat(with);
        }
    }
}

pub fn invite(area: El, screen: &Screen, theme: &Theme) -> El {
    let name = field(
        "guest-name",
        "Who is it for?",
        &screen.guest_name,
        theme,
        |s| &mut s.guest_name,
    );
    let make = button("make-invite", "Copy invite").on_press(Screen::make_invite);
    let area = area
        .child(title("Invite someone", theme))
        .child(note(
            "You will see this name for them. The invite does not contain it.",
            theme,
        ))
        .child(name)
        .child(row().gap(8.0).child(make).child(done("Cancel", theme)));
    if screen.invites.is_empty() {
        return area;
    }
    let mut unused = col().key("unused").w_full().gap(6.0);
    for (index, invite) in screen.invites.iter().enumerate() {
        unused = unused.child(unused_invite(index, invite, theme));
    }
    area.child(note("Not used yet:", theme))
        .child(unused.scroll(ScrollSpec::default()).grow(1.0).min_h(0.0))
}

fn unused_invite(index: usize, invite: &Unused, theme: &Theme) -> El {
    let address = invite.address;
    let left = match invite.days {
        _ if invite.spoiled => format!(
            "{}, does not work any more, because someone sent something damaged. Please make a new one",
            invite.name
        ),
        0 => format!("{}, ends as soon as you are online", invite.name),
        1 => format!("{}, for one more day", invite.name),
        days => format!("{}, for {days} more days", invite.name),
    };
    let withdraw = quiet_button("withdraw", "Withdraw", theme).key(format!("withdraw-{index}"));
    row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(note(left, theme).grow(1.0).min_w(0.0))
        .child(withdraw.on_press(move |screen: &mut Screen| screen.withdraw(address)))
}

pub fn new_invite(area: El, invite: &str, theme: &Theme) -> El {
    let copy = invite.to_owned();
    area.child(title("Your invite is copied", theme))
        .child(note(
            "Send it to one person, over a channel you trust. It works once, for 14 days. You will be asked \
             before whoever uses it becomes a contact.",
            theme,
        ))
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
                    quiet_button("copy", "Copy again", theme)
                        .on_press(move |_: &mut Screen, tx: &mut Tx| tx.copy(copy.clone())),
                )
                .child(done("Done", theme)),
        )
}

pub fn use_invite(area: El, screen: &Screen, theme: &Theme) -> El {
    let name = field(
        "contact-name",
        "What you call this person",
        &screen.contact_name,
        theme,
        |s| &mut s.contact_name,
    );
    let invite = field(
        "invite-field",
        "Paste the invite",
        &screen.invite,
        theme,
        |s| &mut s.invite,
    );
    let own = field(
        "own-name",
        "Your name is not sent",
        &screen.own_name,
        theme,
        |s| &mut s.own_name,
    );
    let add = button("add", "Ask to be a contact").on_press(Screen::use_invite);
    area.child(title("Use an invite", theme))
        .child(name)
        .child(invite)
        .child(note(
            "They will see this name for you. Empty it to send none. They also get the address of your relay \
             and a code for your account, and nothing else.",
            theme,
        ))
        .child(own)
        .child(row().gap(8.0).child(add).child(done("Cancel", theme)))
}

/// Someone used our invite. What they wrote themselves is hidden at first, because it could be abuse.
pub fn request(area: El, screen: &Screen, chat: &Chat, theme: &Theme) -> El {
    let name = &chat.name;
    let area = area
        .child(title(format!("Was it {name}?"), theme))
        .child(note(
            format!(
                "Someone used the invite you made for {name}. Ask {name} in person or another way whether it was \
                 them. Until you accept, they get no answer. If you decline, they are not told."
            ),
            theme,
        ));
    let area = match doubt(chat) {
        Some(doubt) => area.child(warning(doubt).key("doubt")),
        None => area,
    };
    let area = if chat.claimed.is_empty() {
        area.child(note("They did not say their name.", theme))
    } else if screen.revealed == Some(chat.with) {
        let claimed = format!("They call themselves: {}", chat.claimed);
        area.child(note(claimed, theme).key("claimed"))
    } else {
        let show = quiet_button("reveal", "Show the name they chose", theme);
        let with = chat.with;
        let show = show.on_press(move |screen: &mut Screen| screen.revealed = Some(with));
        area.child(row().child(show))
    };
    let decline = quiet_button("decline", "Decline", theme).on_press(Screen::delete);
    let accept = button("allow", "Yes, accept").on_press(Screen::allow);
    area.child(row().gap(8.0).child(accept).child(decline))
}

/// Why the name of someone could mislead, if it could.
pub fn doubt(chat: &Chat) -> Option<String> {
    Some(match chat.doubts.first()? {
        Doubt::Resembles(other) => format!(
            "Careful: this name can be mistaken for your contact {other}. Anyone can choose any name."
        ),
        Doubt::Official => {
            "Careful: this name sounds like support or staff. Alkanet never contacts you in a chat, and nobody \
             needs your passphrase."
                .to_owned()
        }
    })
}

fn title(content: impl Into<String>, theme: &Theme) -> El {
    text(content.into()).font(type_::TITLE).color(theme.text)
}
