// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The practice of comparing codes, for pictures: `--snap screen.png --scene practice-check`.

use crate::scenes::chat;
use alkanet_messaging_ui::{Panel, Practice, Screen, Step};

fn at(screen: &mut Screen, step: Step) {
    chat(screen);
    let in_chat = true;
    screen.panel = Panel::Practice(Practice { step, in_chat });
}

pub fn start(screen: &mut Screen) {
    at(screen, Step::Start);
}

pub fn check(screen: &mut Screen) {
    at(screen, Step::Check { between: false });
    screen.practice_code = rune::TextEdit::new("97531 86420 97531 86420 97531 86420");
}

pub fn same(screen: &mut Screen) {
    at(screen, Step::Same);
}

pub fn different(screen: &mut Screen) {
    at(screen, Step::Different { between: true });
}
