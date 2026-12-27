// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Leads a person through comparing codes with a contact. See ADR-0031.
//!
//! There is no button that only says "checked", because people press it without comparing.

use crate::forms::done;
use crate::parts::{button, field, note, quiet_button};
use crate::screen::{Chat, Panel, Screen};
use alkanet_messaging_core::{Compared, Standing, Way};
use rune::tok::{Theme, type_};
use rune::{El, TextEdit, row, text};

/// A comparison that succeeded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Checked {
    pub way: Way,
    /// How many whole days ago.
    pub days: u64,
}

impl Screen {
    pub(crate) fn start_check(&mut self) {
        let standing = self.open_chat().map(|chat| chat.standing);
        if standing == Some(Standing::Unconfirmed) {
            self.problem = Some(
                "You can compare codes as soon as this person has been online and answered."
                    .to_owned(),
            );
            return;
        }
        self.code = TextEdit::default();
        if let Some(own) = self.attempt(|backend| backend.code()) {
            self.own_code = own;
            self.show(Panel::HowToCheck);
        }
    }

    fn compare(&mut self, way: Way) {
        let Some(with) = self.open else {
            return;
        };
        let entered = self.code.text.clone();
        let Some(compared) = self.attempt(|backend| backend.compare(with, &entered, way)) else {
            return;
        };
        let problem = match compared {
            Compared::Same => {
                self.refresh();
                self.show(Panel::Chat);
                return;
            }
            Compared::Different => {
                self.show(Panel::Different(way));
                return;
            }
            Compared::Incomplete => {
                "A code has 30 digits. Some are missing, or there are too many."
            }
            Compared::Own => {
                "This is your own code. Please enter the one that they see on their device."
            }
            Compared::FromChat => {
                "This code was written in a chat. Someone in between could have written it, so it proves nothing. \
                 Please ask in person or in a call."
            }
        };
        self.problem = Some(problem.to_owned());
    }
}

/// Whether we know who this is. People should see it before they write something private.
pub fn state(chat: &Chat) -> Option<String> {
    let name = &chat.name;
    if chat.standing != Standing::Confirmed {
        return None;
    }
    let Some(checked) = chat.checked else {
        return Some(format!(
            "Not checked: you have not compared codes with {name} yet, so this could be someone else."
        ));
    };
    let when = match checked.days {
        0 => "today".to_owned(),
        1 => "yesterday".to_owned(),
        days => format!("{days} days ago"),
    };
    Some(match checked.way {
        Way::Together => format!("Checked: you compared codes in person {when}."),
        Way::Call => format!(
            "Partly checked: you compared codes in a call {when}. Voices and faces can be imitated, so do it again \
             when you meet."
        ),
    })
}

pub fn how(area: El, chat: &Chat, theme: &Theme) -> El {
    let name = &chat.name;
    let way = |key, label, way| {
        let choice = quiet_button(key, label, theme);
        choice.on_press(move |screen: &mut Screen| screen.show(Panel::Check(way)))
    };
    area.child(title(format!("Is this really {name}?"), theme))
        .child(note(
            format!(
                "You find out by comparing codes, and both of you need the app open. How do you talk to {name} right \
                 now? This chat does not count, because someone in between could change what it says."
            ),
            theme,
        ))
        .child(
            row()
                .gap(8.0)
                .child(way("together", "We are together", Way::Together))
                .child(way("call", "In a call", Way::Call))
                .child(done("Not now", theme)),
        )
}

pub fn check(area: El, screen: &Screen, chat: &Chat, way: Way, theme: &Theme) -> El {
    let name = &chat.name;
    let explanation = match way {
        Way::Together => format!(
            "{name} opens this chat, presses Check and chooses the same. Then each of you enters the code that the \
             other device shows."
        ),
        Way::Call => format!(
            "Call {name} yourself, with a number you already had. Do not answer a call for this. {name} opens this \
             chat and presses Check. Then read your codes to each other."
        ),
    };
    let code = field(
        "their-code",
        "The code of the other person",
        &screen.code,
        theme,
        |screen| &mut screen.code,
    );
    let compare = button("compare", "Compare");
    let compare = compare.on_press(move |screen: &mut Screen| screen.compare(way));
    area.child(title(format!("Compare codes with {name}"), theme))
        .child(note(explanation, theme))
        .child(note("Your code:", theme))
        .child(
            text(in_groups(&screen.own_code))
                .key("own-code")
                .font(type_::TITLE.lh(24.0))
                .color(theme.text)
                .w_full()
                .wrap(),
        )
        .child(code)
        .child(row().gap(8.0).child(compare).child(done("Cancel", theme)))
}

pub fn different(area: El, chat: &Chat, way: Way, theme: &Theme) -> El {
    let name = &chat.name;
    let again = button("again", "Enter it again");
    let again = again.on_press(move |screen: &mut Screen| screen.show(Panel::Check(way)));
    area.child(title("The codes are different", theme))
        .child(crate::parts::warning(format!(
            "Check every digit once more. If they are still different, someone else may be reading and answering in this \
             chat. Do not write anything private here. Tell {name} in person, delete this chat, and make a new \
             invite."
        ))
        .key("different"))
        .child(row().gap(8.0).child(again).child(done("Back", theme)))
}

fn in_groups(code: &str) -> String {
    let groups = code.as_bytes().chunks(5).map(String::from_utf8_lossy);
    groups.collect::<Vec<_>>().join("  ")
}

fn title(content: impl Into<String>, theme: &Theme) -> El {
    text(content.into()).font(type_::TITLE).color(theme.text)
}
