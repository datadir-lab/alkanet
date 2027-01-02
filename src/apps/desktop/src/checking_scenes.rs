// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Comparing codes and its practice, for pictures: `--snap screen.png --scene practice-check`.

use crate::scene_start::chat;
use alkanet_messaging_core::Way;
use alkanet_messaging_ui::{Panel, Screen};

/// The codes to compare, with a pretended code of ours.
pub fn check(screen: &mut Screen, way: Way) {
    chat(screen);
    screen.set_own_code("0123456789".repeat(3));
    screen.panel = Panel::Check(way);
}

pub mod practice {
    use crate::scene_start::chat;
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
}
