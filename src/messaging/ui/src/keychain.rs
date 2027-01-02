// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The keychain of the computer can open the chats when the app starts. Only the passphrase turns it on, and only the
//! passphrase opens the chats after a lock. See ADR-0070 and ADR-0049.

use crate::backend::{Backend, Refusal};
use crate::fields::field;
use crate::inputs::Input;
use crate::parts::{button, heading, note, problem, quiet_button};
use crate::screen::{Panel, Screen};
use crate::tr;
use rune::tok::Theme;
use rune::{El, Tx, row};

/// Whether the keychain of this computer opens the chats when the app starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SystemUnlock {
    /// This computer has no keychain that the app can use.
    #[default]
    Unavailable,
    Off,
    On,
}

/// What the screens need to turn it on and off.
pub trait Unlocking {
    fn system_unlock(&self) -> SystemUnlock;

    /// Turns it on, if the passphrase is right.
    ///
    /// # Errors
    /// [`Refusal::Passphrase`] if the passphrase is wrong, and [`Refusal::Other`] if the keychain or the disk failed.
    /// Nothing is turned on then.
    fn turn_on_system_unlock(&mut self, passphrase: &str) -> Result<(), Refusal>;

    /// Deletes the key from the keychain and the slot from the disk.
    ///
    /// # Errors
    /// If one of them could not be deleted. The slot is deleted first, so the keychain alone opens nothing.
    fn turn_off_system_unlock(&mut self) -> Result<(), String>;
}

impl Screen {
    /// Whether the keychain opens the chats when the app starts. Unavailable while the chats are locked.
    #[must_use]
    pub fn system_unlock(&self) -> SystemUnlock {
        (self.backend.as_ref()).map_or(SystemUnlock::Unavailable, |backend| backend.system_unlock())
    }

    /// Shows the chats that the keychain opened when the app started, or the reason on the first screen.
    pub fn open_with(&mut self, opened: Result<Box<dyn Backend>, String>) {
        match opened {
            Ok(backend) => {
                self.used_at = backend.seconds();
                self.backend = Some(backend);
                self.refresh();
            }
            Err(reason) => self.problem = Some(reason),
        }
    }

    fn turn_on_system_unlock(&mut self, tx: &mut Tx) {
        if !self.are_complete(&[Input::Current], tx) {
            return;
        }
        let Some(backend) = self.backend.as_mut() else {
            return;
        };
        let result = self
            .current
            .expose_secret(|passphrase| backend.turn_on_system_unlock(passphrase));
        match result {
            Ok(()) => {
                self.current.clear();
                self.refresh();
                self.open_me();
            }
            Err(Refusal::Passphrase(problem)) => self.refuse(Input::Current, problem, tx),
            Err(Refusal::Other(problem) | Refusal::Invite(problem)) => self.problem = Some(problem),
        }
    }

    fn turn_off_system_unlock(&mut self) {
        if let Some(backend) = self.backend.as_mut()
            && let Err(problem) = backend.turn_off_system_unlock()
        {
            self.problem = Some(problem);
        }
        self.refresh();
    }

    fn close_system_unlock(&mut self) {
        self.current.clear();
        self.open_me();
    }
}

/// The part of the lock settings about the keychain.
pub fn settings(screen: &Screen, theme: &Theme) -> El {
    let (label, on) = match screen.system_unlock() {
        SystemUnlock::Unavailable => {
            return note(tr!("keychain.missing"), theme).key("keychain-missing");
        }
        SystemUnlock::Off => (tr!("keychain.turn-on"), false),
        SystemUnlock::On => (tr!("keychain.turn-off"), true),
    };
    let switch =
        quiet_button("keychain-switch", label, theme).on_press(move |screen: &mut Screen| {
            if on {
                screen.turn_off_system_unlock();
            } else {
                screen.show(Panel::SystemUnlock);
            }
        });
    let state = if on {
        tr!("keychain.on")
    } else {
        tr!("keychain.off")
    };
    rune::col()
        .gap(8.0)
        .child(note(state, theme).key("keychain-state"))
        .child(note(tr!("keychain.warning"), theme).key("keychain-warning"))
        .child(row().child(switch))
}

/// The question for the passphrase that turns it on.
pub fn view(body: El, screen: &Screen, theme: &Theme) -> El {
    let mut body = body
        .child(heading(tr!("keychain.title"), theme))
        .child(note(tr!("keychain.warning"), theme))
        .child(note(tr!("keychain.restart"), theme))
        .child(field(screen, Input::Current, theme));
    if let Some(problem) = problem(screen) {
        body = body.child(problem);
    }
    let on = button("keychain-on", tr!("keychain.turn-on")).on_press(Screen::turn_on_system_unlock);
    let cancel = quiet_button("cancel-keychain", tr!("button.cancel"), theme)
        .on_press(Screen::close_system_unlock);
    body.child(row().gap(8.0).child(on).child(cancel))
}
