// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Locking the app, by hand or after a pause, and what the list of chats shows. See ADR-0049.

use crate::changing::open_button;
use crate::parts::{accent, note, quiet_button, round_button, section};
use crate::screen::Screen;
use crate::signs::LOCK;
use crate::{Refusal, tr};
use alkanet_messaging_core::{Habits, Pause};
use rune::tok::Theme;
use rune::{El, row};
use std::cell::Cell;
use std::mem;

/// Whether the system can keep the window out of screenshots. Only Windows and macOS can (ADR-0065).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hiding {
    Possible,
    Impossible,
}

impl Hiding {
    #[must_use]
    pub const fn of_this_system() -> Self {
        if cfg!(any(target_os = "windows", target_os = "macos")) {
            Self::Possible
        } else {
            Self::Impossible
        }
    }

    /// What the screens on this thread show. Tests and pictures pretend to be on another system.
    pub fn pretend(self) {
        SYSTEM.set(self);
    }

    fn here() -> Self {
        SYSTEM.get()
    }
}

thread_local! {
    static SYSTEM: Cell<Hiding> = const { Cell::new(Hiding::of_this_system()) };
}

/// What the screens need to lock themselves.
pub trait Locking {
    fn habits(&self) -> Habits;

    fn set_habits(&mut self, habits: Habits);

    /// The time in seconds since 1970. It goes on while the computer sleeps.
    fn seconds(&self) -> u64;
}

impl Screen {
    /// Closes the chats and forgets everything on the screen, also what was not sent. Only the passphrase opens them.
    pub fn lock(&mut self) {
        let Some(backend) = &self.backend else {
            return;
        };
        // The change of the passphrase would go on without anybody to see how it ends.
        if matches!(self.change, Some(crate::Change::Running(..))) {
            self.problem = Some(tr!("change.wait").to_owned());
            return;
        }
        // They would be lost.
        if let Some(reason) = backend.problem() {
            self.problem = Some(tr!("lock.unsaved", reason = reason));
            return;
        }
        let none = Box::new(|_: &crate::Start<'_>| Err(Refusal::Other(String::new())));
        let connect = mem::replace(&mut self.connect, none);
        let attention = self.seen.attention;
        *self = Self::new(connect, true, self.shortest);
        self.seen.attention = attention;
    }

    /// Locks if nobody used the app for long enough. Returns the seconds until then, if it can happen.
    pub fn rest(&mut self) -> Option<u64> {
        let pause = self.habits.pause?.seconds();
        let now = self.backend.as_ref()?.seconds();
        // Someone could have set the clock back.
        self.used_at = self.used_at.min(now);
        let left = (self.used_at + pause).saturating_sub(now);
        if left > 0 {
            return Some(left);
        }
        self.lock();
        None
    }

    /// Someone uses the app. If the pause is over by now, it locks instead, because it could be someone else.
    pub fn touch(&mut self) {
        self.rest();
        if let Some(backend) = &self.backend {
            self.used_at = backend.seconds();
        }
    }

    fn set_habits(&mut self, habits: Habits) {
        if let Some(backend) = &mut self.backend {
            backend.set_habits(habits);
        }
        self.refresh();
    }
}

/// Watches whether anybody uses what is inside.
pub fn watched(inside: El) -> El {
    inside
        .on_any_press(|screen: &mut Screen, _, _, _| screen.touch())
        .on_pointer_move(|screen: &mut Screen, _| screen.touch())
        .on_key_preview(|screen: &mut Screen, _, _| {
            screen.touch();
            // If it is locked now, the key was meant for something that is gone.
            !screen.is_connected()
        })
}

pub fn lock_button(theme: &Theme) -> El {
    round_button("lock", &LOCK, tr!("lock.now"), theme).on_press(Screen::lock)
}

/// The part of our own page about this device.
pub fn view(screen: &Screen, theme: &Theme) -> El {
    let habits = screen.habits;
    let choices = [
        ("pause-none", tr!("lock.never"), None),
        ("pause-short", tr!("lock.short"), Some(Pause::Short)),
        ("pause-hour", tr!("lock.hour"), Some(Pause::Hour)),
    ];
    let mut pauses = row().gap(8.0);
    for (key, label, pause) in choices {
        let button = quiet_button(key, label, theme)
            .on_press(move |screen: &mut Screen| screen.set_habits(Habits { pause, ..habits }));
        pauses = pauses.child(if habits.pause == pause {
            button.fill(accent())
        } else {
            button
        });
    }
    let label = if habits.hides_messages {
        tr!("lock.show-messages")
    } else {
        tr!("lock.hide-messages")
    };
    let hiding =
        quiet_button("hide-messages", label, theme).on_press(move |screen: &mut Screen| {
            screen.set_habits(Habits {
                hides_messages: !habits.hides_messages,
                ..habits
            });
        });
    let section = section(tr!("lock.title"), theme)
        .child(note(tr!("lock.about"), theme))
        .child(pauses)
        .child(note(tr!("lock.list"), theme))
        .child(row().child(hiding));
    capture(section, screen, theme)
        .child(note(tr!("change.short"), theme))
        .child(row().child(open_button(theme)))
        .child(crate::keychain::settings(screen, theme))
}

/// Whether screenshots and screen sharing may show the window. See ADR-0065.
fn capture(section: El, screen: &Screen, theme: &Theme) -> El {
    if Hiding::here() == Hiding::Impossible {
        return section.child(note(tr!("lock.capture-impossible"), theme));
    }
    let habits = screen.habits;
    let label = if habits.allows_capture {
        tr!("lock.hide-window")
    } else {
        tr!("lock.show-window")
    };
    let switch = quiet_button("hide-window", label, theme).on_press(move |screen: &mut Screen| {
        screen.set_habits(Habits {
            allows_capture: !habits.allows_capture,
            ..habits
        });
    });
    section
        .child(note(tr!("lock.capture"), theme))
        .child(row().child(switch))
}
