// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Our own page, for pictures of how choosing our picture goes.

use crate::pretended::Pretended;
use crate::scenes::me_with;
use alkanet_messaging_ui::Screen;

pub fn none(screen: &mut Screen) {
    me_with(screen, || Pretended {
        has_no_face: true,
        ..Pretended::default()
    });
}

pub fn trouble(screen: &mut Screen) {
    me_with(screen, Pretended::with_face_trouble);
}
