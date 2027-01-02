// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A public address whose card no longer fits on a relay, for pictures:
//! `--snap screen.png --scene public-too-large`, and `--scene me-too-large` for the summary next to our name.

use crate::pretended::{Pretended, chat_id};
use crate::scene_start::entered;
use crate::scenes::Scene;
use alkanet_messaging_ui::{Panel, Screen, Visible};

/// Added to [`crate::scenes::SCENES`] when the window is made.
pub const SCENES: &[Scene] = &[("public-too-large", panel), ("me-too-large", summary)];

fn panel(screen: &mut Screen) {
    too_large(screen, Panel::Public);
}

fn summary(screen: &mut Screen) {
    too_large(screen, Panel::Me);
}

/// Also in a narrow window, which shows the panel instead of the chats.
fn too_large(screen: &mut Screen, panel: Panel) {
    entered(screen, || Pretended {
        visible: Some(Visible::TooLarge),
        ..Pretended::default()
    });
    screen.refresh();
    screen.show_chat(chat_id(1));
    screen.panel = panel;
}
