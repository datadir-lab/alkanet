// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A new passphrase, which gives every chat a new key. See ADR-0059.

use crate::fields::field;
use crate::inputs::Input;
use crate::parts::{button, heading, note, problem, quiet_button};
use crate::screen::{Panel, Screen};
use crate::tr;
use rune::tok::Theme;
use rune::{El, Tx, row};

const ASKED: [Input; 3] = [Input::Current, Input::Passphrase, Input::Repeated];

/// How a change of the passphrase goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// Chats done, of all of them.
    Running(u64, u64),
    Done,
    /// The current passphrase is wrong. Nothing changed.
    Wrong,
    /// Sentences for people, which say whether the old passphrase still works.
    Failed(String),
}

/// What the screens need to change the passphrase.
pub trait Changing {
    /// Starts the change, and returns at once. [`Changing::change`] tells how it goes.
    fn change_passphrase(&mut self, current: &str, new: &str);

    /// The change that was started last, if it was not forgotten.
    fn change(&self) -> Option<Change>;

    /// Forgets a change that ended.
    fn forget_change(&mut self);
}

impl Screen {
    /// Starts the change, if the form is complete.
    pub fn change_passphrase(&mut self, tx: &mut Tx) {
        if self.change.is_some() || !self.are_complete(&ASKED, tx) {
            return;
        }
        let Some(backend) = self.backend.as_mut() else {
            return;
        };
        self.current.expose_secret(|current| {
            self.passphrase
                .expose_secret(|new| backend.change_passphrase(current, new));
        });
        self.change = backend.change();
    }

    /// Takes in what the change says now.
    pub(crate) fn changed(&mut self) {
        let Some(backend) = self.backend.as_mut() else {
            return;
        };
        match self.change.clone() {
            Some(Change::Done) => self.clear_passphrases(),
            Some(Change::Wrong) => {
                backend.forget_change();
                self.change = None;
                self.refuse_quietly(Input::Current, tr!("change.wrong").to_owned());
            }
            Some(Change::Failed(reason)) => {
                backend.forget_change();
                self.change = None;
                self.problem = Some(reason);
            }
            Some(Change::Running(..)) | None => {}
        }
    }

    fn clear_passphrases(&mut self) {
        self.current.clear();
        self.passphrase.clear();
        self.repeated.clear();
    }

    /// Back to our own page, and the change is forgotten once it ended.
    fn close_change(&mut self) {
        if matches!(self.change, Some(Change::Running(..))) {
            return;
        }
        if let Some(backend) = self.backend.as_mut() {
            backend.forget_change();
        }
        self.change = None;
        self.clear_passphrases();
        self.open_me();
    }
}

pub fn view(body: El, screen: &Screen, theme: &Theme) -> El {
    let body = body.child(heading(tr!("change.title"), theme));
    match &screen.change {
        Some(Change::Running(done, all)) => {
            let percent = (done * 100).checked_div(*all).unwrap_or(0);
            body.child(note(tr!("change.running"), theme))
                .child(note(tr!("change.progress", percent = percent), theme).key("progress"))
        }
        Some(Change::Done) => body.child(note(tr!("change.done"), theme)).child(
            row().child(button("change-done", tr!("button.done")).on_press(Screen::close_change)),
        ),
        _ => form(body, screen, theme),
    }
}

fn form(mut body: El, screen: &Screen, theme: &Theme) -> El {
    body = body
        .child(note(tr!("change.about"), theme))
        .child(note(tr!("change.copies"), theme));
    for input in ASKED {
        body = body.child(field(screen, input, theme));
    }
    if let Some(problem) = problem(screen) {
        body = body.child(problem);
    }
    let change = button("change", tr!("change.button")).on_press(Screen::change_passphrase);
    let cancel =
        quiet_button("cancel-change", tr!("button.cancel"), theme).on_press(Screen::close_change);
    body.child(row().gap(8.0).child(change).child(cancel))
}

/// Opens the form from the part about this device.
pub fn open_button(theme: &Theme) -> El {
    quiet_button("change-passphrase", tr!("change.open"), theme)
        .on_press(|screen: &mut Screen| screen.show(Panel::NewPassphrase))
}
