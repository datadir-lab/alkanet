// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A new passphrase, which gives every chat a new key. See ADR-0059.

use crate::fields::field;
use crate::inputs::Input;
use crate::parts::{accent, button, heading, note, problem, quiet_button};
use crate::screen::{Panel, Screen};
use crate::tr;
use rune::tok::{Theme, radius, type_};
use rune::{El, Tx, col, row, text};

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

    /// Takes in what the change says now, and why a call ended by itself. It runs after every refresh.
    pub(crate) fn changed(&mut self) {
        let Some(backend) = self.backend.as_mut() else {
            return;
        };
        if let Some(why) = backend.call_ended() {
            self.problem = Some(why);
        }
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
    if screen.panel == Panel::SystemUnlock {
        return crate::keychain::view(body, screen, theme);
    }
    let body = body.child(heading(tr!("change.title"), theme));
    match &screen.change {
        Some(Change::Running(done, all)) => progress(body, *done, *all, theme),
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

/// Which step runs, and how far the whole change got in percent. The keys come first and take about two seconds,
/// without news, so that step shows a little progress instead of none.
const fn step(done: u64, all: u64) -> (usize, u64) {
    if all == 0 {
        (0, 5)
    } else if done < all {
        (1, 10 + done * 85 / all)
    } else {
        (2, 95)
    }
}

/// A count with a comma every three digits, such as 3,100.
fn grouped(count: u64) -> String {
    let digits = count.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

fn progress(body: El, done: u64, all: u64, theme: &Theme) -> El {
    let (current, percent) = step(done, all);
    let share = f32::from(u16::try_from(percent).unwrap_or(100));
    let filled = row().grow(share).h_full().radius(radius::SM).fill(accent());
    let bar = row()
        .key("progress")
        .w_full()
        .h(10.0)
        .radius(radius::SM)
        .fill(theme.control_track)
        .child(filled)
        .child(row().grow(100.0 - share));
    let copying = if all == 0 {
        tr!("change.step.encrypt").to_owned()
    } else {
        tr!("change.step.copy", done = grouped(done), all = grouped(all))
    };
    let names = [
        tr!("change.step.keys").to_owned(),
        copying,
        tr!("change.step.finish").to_owned(),
    ];
    let mut steps = col().gap(10.0);
    for (index, name) in names.into_iter().enumerate() {
        let (sign, color) = match index.cmp(&current) {
            std::cmp::Ordering::Less => ("✓", accent()),
            std::cmp::Ordering::Equal => ("●", theme.text),
            std::cmp::Ordering::Greater => ("○", theme.text_secondary),
        };
        let line = row()
            .gap(12.0)
            .center_y()
            .child(text(sign).font(type_::LABEL).color(color).w(18.0))
            .child(text(name).font(type_::BODY).color(color));
        steps = steps.child(line);
    }
    let percent = text(tr!("change.progress", percent = percent)).font(type_::LABEL);
    body.child(note(tr!("change.running"), theme))
        .child(
            col()
                .gap(8.0)
                .child(bar)
                .child(percent.color(theme.text_secondary)),
        )
        .child(steps)
}

/// Opens the form from the part about this device.
pub fn open_button(theme: &Theme) -> El {
    quiet_button("change-passphrase", tr!("change.open"), theme)
        .on_press(|screen: &mut Screen| screen.show(Panel::NewPassphrase))
}

#[cfg(test)]
mod tests {
    use super::{grouped, step};

    #[test]
    fn counts_get_a_comma_every_three_digits() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1_240), "1,240");
        assert_eq!(grouped(1_234_567), "1,234,567");
    }

    #[test]
    fn the_bar_moves_through_the_three_steps() {
        assert_eq!(step(0, 0), (0, 5));
        assert_eq!(step(0, 100), (1, 10));
        assert_eq!(step(50, 100), (1, 52));
        assert_eq!(step(100, 100), (2, 95));
    }
}
