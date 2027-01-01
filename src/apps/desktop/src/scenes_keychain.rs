// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The keychain in each state, for pictures. See ADR-0070.

use crate::pretended::{Pretended, chat_id};
use crate::scenes::pretend;
use alkanet_messaging_ui::{Backend, Panel, Refusal, Screen, Start, SystemUnlock, tr};

fn me(screen: &mut Screen, system: SystemUnlock, panel: Panel) {
    let connect = Box::new(move |_: &Start<'_>| -> Result<Box<dyn Backend>, Refusal> {
        Ok(Box::new(Pretended {
            system,
            ..Pretended::default()
        }))
    });
    *screen = Screen::new(connect, true, 12);
    let _ = screen.enter();
    screen.open = Some(chat_id(1));
    screen.refresh();
    screen.panel = panel;
}

pub fn off(screen: &mut Screen) {
    me(screen, SystemUnlock::Off, Panel::Me);
}

pub fn on(screen: &mut Screen) {
    me(screen, SystemUnlock::On, Panel::Me);
}

pub fn missing(screen: &mut Screen) {
    me(screen, SystemUnlock::Unavailable, Panel::Me);
}

pub fn ask(screen: &mut Screen) {
    me(screen, SystemUnlock::Off, Panel::SystemUnlock);
}

/// The first screen after the keychain did not open the chats.
pub fn failed(screen: &mut Screen) {
    pretend(screen, true);
    screen.problem = Some(tr!("keychain.failed").to_owned());
}
