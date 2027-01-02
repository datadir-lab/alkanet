// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Scenes in which a copy of a device wrote (ADR-0072).

use crate::pretended::{Pretended, chat_id};
use crate::scene_start::entered;
use alkanet_messaging_ui::{Panel, Screen};

/// A copy of a device wrote (ADR-0072).
pub fn copied(screen: &mut Screen, number: u8) {
    entered(screen, || Pretended {
        copied: Some("5f3a"),
        ..Pretended::default()
    });
    screen.open = Some(chat_id(number));
    screen.refresh();
}

/// The question before unblocking a chat that a copy blocked.
pub fn copied_unblock(screen: &mut Screen) {
    copied(screen, 2);
    screen.panel = Panel::Unblock;
}
