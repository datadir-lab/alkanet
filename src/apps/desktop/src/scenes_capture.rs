// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Pictures of the switch that keeps the window out of screenshots. See ADR-0065.

use crate::pretended::Pretended;
use crate::scenes::Scene;
use alkanet_messaging_ui::{Backend, Hiding, Panel, Refusal, Screen, Start};

/// Added to [`crate::scenes::SCENES`] when the window is made.
pub const SCENES: &[Scene] = &[
    ("screenshots-hidden", hidden),
    ("screenshots-allowed", allowed),
    ("screenshots-impossible", impossible),
];

/// Every scene, for `--snap`. Made once, when the window is made.
pub fn all() -> &'static [Scene] {
    [
        crate::scenes::SCENES,
        SCENES,
        crate::narrow_scenes::SCENES,
        crate::pretended_relaying::SCENES,
    ]
    .concat()
    .leak()
}

fn hidden(screen: &mut Screen) {
    me(screen, Hiding::Possible, false);
}

fn allowed(screen: &mut Screen) {
    me(screen, Hiding::Possible, true);
}

fn impossible(screen: &mut Screen) {
    me(screen, Hiding::Impossible, false);
}

/// Our own page, on a system that can hide the window from screenshots or not.
fn me(screen: &mut Screen, hiding: Hiding, allows_capture: bool) {
    let connect = Box::new(move |_: &Start<'_>| -> Result<Box<dyn Backend>, Refusal> {
        Ok(Box::new(Pretended {
            allows_capture,
            ..Pretended::default()
        }))
    });
    *screen = Screen::new(connect, true, 12);
    let _ = screen.enter();
    screen.refresh();
    hiding.pretend();
    screen.panel = Panel::Me;
}
