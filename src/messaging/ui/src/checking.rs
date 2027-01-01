// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Leads a person through comparing codes with a contact. See ADR-0031.
//!
//! There is no button that only says "checked", because people press it without comparing.

use crate::chat_id::Account;
use crate::chats::Chat;
use crate::fields::field;
use crate::forms::done;
use crate::inputs::Input;
use crate::parts::{button, heading, note, quiet_button};
use crate::scan_code::scan_code;
use crate::screen::{Panel, Screen};
use crate::{tr, tr_count};
use alkanet_messaging_core::{Compared, Standing, Way};
use rune::tok::{Theme, type_};
use rune::{El, TextEdit, Tx, row, text};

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
            self.problem = Some(tr!("check.too-early").to_owned());
            return;
        }
        self.code = TextEdit::default();
        let account = self.open.map_or(Account::Private, |chat| chat.account);
        if let Some(own) = self.attempt(|backend| backend.code(account)) {
            self.set_own_code(own);
            self.show(Panel::HowToCheck);
        }
    }

    fn compare(&mut self, way: Way, tx: &mut Tx) {
        if !self.are_complete(&[Input::Code], tx) {
            return;
        }
        let Some(with) = self.open else {
            return;
        };
        let entered = self.code.text.clone();
        // Before the backend: practice digits must never lead to the warning about someone in between.
        if crate::practising::is_practice_code(&entered) {
            self.refuse(Input::Code, tr!("code.practice").to_owned(), tx);
            return;
        }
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
                tr!("code.incomplete")
            }
            Compared::Own => {
                tr!("code.own")
            }
            Compared::FromChat => {
                tr!("code.from-chat")
            }
            Compared::NotACode => {
                tr!("code.not-a-code")
            }
        };
        self.refuse(Input::Code, problem.to_owned(), tx);
    }
}

/// The same as [`state`] in a few words, for the line below the name.
pub fn brief(chat: &Chat) -> &'static str {
    match chat.checked.map(|checked| checked.way) {
        None => tr!("check.short.none"),
        Some(Way::Together) => tr!("check.short.together"),
        Some(Way::Call) => tr!("check.short.call"),
    }
}

/// Whether we know who this is. People should see it before they write something private.
pub fn state(chat: &Chat) -> Option<String> {
    let name = &chat.name;
    if chat.standing != Standing::Confirmed {
        return None;
    }
    let Some(checked) = chat.checked else {
        return Some(tr!("check.none", name = name));
    };
    let when = match checked.days {
        0 => tr!("check.today").to_owned(),
        days => tr_count!("check.days", days),
    };
    Some(match checked.way {
        Way::Together => tr!("check.together", when = when),
        Way::Call => tr!("check.call", when = when),
    })
}

pub fn how(area: El, chat: &Chat, theme: &Theme) -> El {
    let name = &chat.name;
    let way = |key, label, way| {
        let choice = quiet_button(key, label, theme);
        choice.on_press(move |screen: &mut Screen| screen.show(Panel::Check(way)))
    };
    area.child(heading(tr!("check.how.title", name = name), theme))
        .child(note(tr!("check.how.text", name = name), theme))
        .child(
            row()
                .gap(8.0)
                .child(way("together", tr!("check.how.together"), Way::Together))
                .child(way("call", tr!("check.how.call"), Way::Call))
                .child(done(tr!("check.how.later"), theme)),
        )
        .child(
            row().child(
                quiet_button("practise", tr!("check.how.practise"), theme)
                    .on_press(|screen: &mut Screen| screen.practise(true)),
            ),
        )
}

pub fn check(area: El, screen: &Screen, chat: &Chat, way: Way, theme: &Theme) -> El {
    let name = &chat.name;
    let explanation = match way {
        Way::Together => tr!("check.text.together", name = name),
        Way::Call => tr!("check.text.call", name = name),
    };
    let compare = button("compare", tr!("check.button"));
    let compare = compare.on_press(move |screen: &mut Screen, tx: &mut Tx| screen.compare(way, tx));
    let area = area
        .child(heading(tr!("check.title", name = name), theme))
        .child(note(explanation, theme));
    // Only together: over a video call, a picture is as easy to copy as anything else on the screen.
    let picture = (way == Way::Together).then(|| scan_code(screen, name, theme));
    area.children(picture.flatten())
        .child(note(tr!("check.own"), theme))
        .child(
            text(in_groups(&screen.own_code.digits))
                .key("own-code")
                .font(type_::TITLE.lh(24.0))
                .color(theme.text)
                .w_full()
                .wrap(),
        )
        .child(field(screen, Input::Code, theme))
        .child(
            row()
                .gap(8.0)
                .child(compare)
                .child(done(tr!("button.cancel"), theme)),
        )
}

pub fn different(area: El, chat: &Chat, way: Way, theme: &Theme) -> El {
    let name = &chat.name;
    let again = button("again", tr!("check.different.again"));
    let again = again.on_press(move |screen: &mut Screen| screen.show(Panel::Check(way)));
    area.child(heading(tr!("check.different.title"), theme))
        .child(crate::parts::warning(tr!("check.different.text", name = name)).key("different"))
        .child(
            row()
                .gap(8.0)
                .child(again)
                .child(done(tr!("button.back"), theme)),
        )
}

pub(crate) fn in_groups(code: &str) -> String {
    let groups = code.as_bytes().chunks(5).map(String::from_utf8_lossy);
    groups.collect::<Vec<_>>().join("  ")
}
