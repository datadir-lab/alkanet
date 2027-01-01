// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Trying the comparison of codes with a pretend person, also with someone in between. See ADR-0031.
//!
//! A practice never reaches the backend: no code of the account, no comparison, nothing saved or sent. It has
//! its own field, so that no practice digits end up in a real check, and a real check refuses its codes.

use crate::checking::in_groups;
use crate::fields::field;
use crate::inputs::Input;
use crate::parts::{accent, button, heading, note, quiet_button, warning};
use crate::screen::{Panel, Screen};
use crate::tr;
use alkanet_messaging_core::{Compared, judge};
use rune::tok::{Theme, radius, type_};
use rune::{Color, El, TextEdit, Tx, col, row, text};

/// Our code in the practice. It is fixed, so that it says nothing about the account.
pub const YOURS: &str = "246801357924680135792468013579";
/// The code on the pretend device when nobody is in between.
pub const THEIRS: &str = "975318642097531864209753186420";
/// What someone in between shows on the pretend device instead.
pub const BETWEEN: &str = "555015550255503555045550555506";

/// Below this width of the window, the two devices are shown one below the other.
const NARROW: f32 = 740.0;

/// Where a practice is, and where it was started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Practice {
    pub step: Step,
    /// Started from "Is this really …?" in the open chat, or else from New chat.
    pub in_chat: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// What the check is, and the two ways to try it.
    Start,
    /// The two pretend devices and the field.
    Check { between: bool },
    /// The codes matched.
    Same,
    /// The codes were different.
    Different { between: bool },
}

impl Practice {
    /// Where the arrow and "Done" lead.
    pub(crate) const fn origin(self) -> Panel {
        if self.in_chat {
            Panel::HowToCheck
        } else {
            Panel::New
        }
    }

    const fn at(self, step: Step) -> Panel {
        Panel::Practice(Self { step, ..self })
    }
}

/// Whether someone entered a code of the practice, which must never count in a real check.
pub fn is_practice_code(entered: &str) -> bool {
    let digits: String = entered.chars().filter(char::is_ascii_digit).collect();
    [YOURS, THEIRS, BETWEEN].contains(&digits.as_str())
}

impl Screen {
    pub(crate) fn practise(&mut self, in_chat: bool) {
        self.practice_code = TextEdit::default();
        let step = Step::Start;
        self.show(Panel::Practice(Practice { step, in_chat }));
    }

    /// The same rules as a real check, with the pretend codes instead of the backend.
    fn compare_practice(&mut self, practice: Practice, between: bool, tx: &mut Tx) {
        if !self.are_complete(&[Input::PracticeCode], tx) {
            return;
        }
        let problem = match judge(&self.practice_code.text, YOURS, THEIRS) {
            Compared::Same => return self.show(practice.at(Step::Same)),
            Compared::Own => tr!("code.own"),
            Compared::Incomplete => tr!("code.incomplete"),
            _ => return self.show(practice.at(Step::Different { between })),
        };
        self.refuse(Input::PracticeCode, problem.to_owned(), tx);
    }
}

/// `width` is the width of the window.
pub fn view(area: El, screen: &Screen, practice: Practice, width: f32, theme: &Theme) -> El {
    let area = area.child(banner());
    let name = tr!("practice.name");
    match practice.step {
        Step::Start => area
            .child(heading(tr!("practice.start.title"), theme))
            .child(note(tr!("practice.start.text"), theme))
            .child(choices([
                try_normal(practice, true, theme),
                try_between(practice, false, theme),
            ])),
        Step::Check { between } => check(area, screen, (practice, between), width < NARROW, theme),
        Step::Same => area
            .child(heading(tr!("practice.same.title"), theme))
            .child(note(tr!("practice.same.text", name = name), theme))
            .child(choices([
                try_between(practice, true, theme),
                finish(practice, theme),
            ])),
        Step::Different { between } => {
            let again = button("again", tr!("check.different.again"));
            let again = again.on_press(move |screen: &mut Screen| {
                screen.show(practice.at(Step::Check { between }));
            });
            let why = between.then(|| note(tr!("practice.different.why", name = name), theme));
            area.child(heading(tr!("practice.different.title"), theme))
                .child(warning(tr!("check.different.text", name = name)).key("different"))
                .children(why)
                .child(choices([
                    again,
                    try_normal(practice, false, theme),
                    finish(practice, theme),
                ]))
        }
    }
}

fn check(
    area: El,
    screen: &Screen,
    (practice, between): (Practice, bool),
    narrow: bool,
    theme: &Theme,
) -> El {
    let name = tr!("practice.name");
    let theirs = if between { BETWEEN } else { THEIRS };
    let boxes = [
        device(
            "practice-yours",
            tr!("practice.yours").to_owned(),
            YOURS,
            narrow,
            theme,
        ),
        device(
            "practice-theirs",
            tr!("practice.theirs", name = name),
            theirs,
            narrow,
            theme,
        ),
    ];
    let devices = if narrow { col() } else { row() };
    let devices = devices.w_full().gap(10.0).children(boxes);
    let compare = button("compare", tr!("check.button"));
    let compare = compare.on_press(move |screen: &mut Screen, tx: &mut Tx| {
        screen.compare_practice(practice, between, tx);
    });
    area.child(heading(tr!("practice.check.title", name = name), theme))
        .child(note(tr!("practice.check.text", name = name), theme))
        .child(devices)
        .child(field(screen, Input::PracticeCode, theme))
        .child(row().gap(8.0).child(compare).child(finish(practice, theme)))
}

/// One pretend device with its code.
fn device(key: &'static str, title: String, code: &str, narrow: bool, theme: &Theme) -> El {
    let device = col()
        .key(key)
        .padding(14.0)
        .gap(8.0)
        .radius(radius::LG)
        .fill(theme.card);
    let device = if narrow {
        device.w_full()
    } else {
        device.grow(1.0).min_w(0.0)
    };
    device
        .child(
            text(title)
                .font(type_::TITLE)
                .color(theme.text_secondary)
                .w_full()
                .wrap(),
        )
        .child(
            text(in_groups(code))
                .font(type_::TITLE.lh(24.0))
                .color(theme.text)
                .w_full()
                .wrap(),
        )
}

/// Says on every page that this is a practice.
fn banner() -> El {
    row()
        .key("practice-banner")
        .w_full()
        .px(14.0)
        .py(10.0)
        .radius(radius::MD)
        .fill(accent())
        .child(
            text(tr!("practice.banner"))
                .font(type_::LABEL)
                .color(Color::WHITE)
                .w_full()
                .wrap(),
        )
}

fn choices<const N: usize>(buttons: [El; N]) -> El {
    // Each in a row of its own, so that it keeps its size.
    col()
        .gap(8.0)
        .children(buttons.map(|button| row().child(button)))
}

fn try_normal(practice: Practice, is_main: bool, theme: &Theme) -> El {
    let label = tr!("practice.normal");
    let choice = if is_main {
        button("practise-normal", label)
    } else {
        quiet_button("practise-normal", label, theme)
    };
    choice.on_press(move |screen: &mut Screen| {
        screen.practice_code = TextEdit::default();
        screen.show(practice.at(Step::Check { between: false }));
    })
}

fn try_between(practice: Practice, is_main: bool, theme: &Theme) -> El {
    let label = tr!("practice.between");
    let choice = if is_main {
        button("practise-between", label)
    } else {
        quiet_button("practise-between", label, theme)
    };
    choice.on_press(move |screen: &mut Screen| {
        screen.practice_code = TextEdit::default();
        screen.show(practice.at(Step::Check { between: true }));
    })
}

fn finish(practice: Practice, theme: &Theme) -> El {
    let done = quiet_button("done", tr!("button.done"), theme);
    done.on_press(move |screen: &mut Screen| screen.show(practice.origin()))
}

#[cfg(test)]
#[path = "practising_tests.rs"]
mod tests;
