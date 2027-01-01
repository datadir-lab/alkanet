// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Calls with pretended people, for pictures: `--snap call.png --scene call-running`.

use crate::pretended::{Pretended, chat_id};
use crate::scenes::chat;
use alkanet_messaging_core::Phase;
use alkanet_messaging_ui::{Backend, Panel, Refusal, Screen, Start};

pub fn incoming(screen: &mut Screen) {
    calls(screen, Some(Phase::Ringing));
}

pub fn outgoing(screen: &mut Screen) {
    calls(screen, Some(Phase::Calling));
}

pub fn running(screen: &mut Screen) {
    calls(screen, Some(Phase::Running));
}

/// Pretended Tor is never reachable, so the call does not start.
pub fn no_tor(screen: &mut Screen) {
    calls(screen, None);
    screen.call();
}

/// The switch, while calls are off.
pub fn switch(screen: &mut Screen) {
    chat(screen);
    screen.panel = Panel::About;
}

/// Calls with Ana are allowed, and her call rings or runs.
fn calls(screen: &mut Screen, call: Option<Phase>) {
    let connect = Box::new(move |_: &Start<'_>| -> Result<Box<dyn Backend>, Refusal> {
        let calls = true;
        Ok(Box::new(Pretended {
            calls,
            call,
            tor_runs: call.is_some(),
            ..Pretended::default()
        }))
    });
    *screen = Screen::new(connect, true, 12);
    let _ = screen.enter();
    screen.open = Some(chat_id(1));
    screen.refresh();
}
