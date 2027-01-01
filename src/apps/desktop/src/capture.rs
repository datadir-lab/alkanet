// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Keeps the window out of screenshots, recordings and screen sharing, unless the person allows them. See ADR-0065.
//!
//! The system does this at best: Windows and macOS hide the window, Linux does not, and a camera always sees it.

use alkanet_messaging_ui::Screen;
use rune::WindowHandle;
use std::cell::RefCell;

/// What the window was asked for last.
pub(crate) struct Capture {
    window: Option<WindowHandle>,
    /// The window opens hidden, before its first picture (see `crate::window`).
    hidden: bool,
}

impl Capture {
    pub(crate) const fn new() -> Self {
        Self {
            window: None,
            hidden: true,
        }
    }

    /// The window exists. The system keeps what it was asked for when it makes the window again.
    pub(crate) fn opened(&mut self, window: &WindowHandle) {
        if self.window.is_none() {
            self.window = Some(window.clone());
        }
    }

    /// Whether the window should be hidden, and was not asked for it yet. While the app is locked, the choice is
    /// not known, and the window stays hidden.
    pub(crate) fn change(&mut self, screen: &Screen) -> Option<bool> {
        let hidden = !screen.habits.allows_capture;
        (hidden != self.hidden && self.window.is_some()).then(|| {
            self.hidden = hidden;
            hidden
        })
    }

    /// Asks the window for what the screen says.
    pub(crate) fn follow(&mut self, screen: &Screen) {
        if let (Some(hidden), Some(window)) = (self.change(screen), &self.window) {
            window.set_exclude_from_capture(hidden);
        }
    }
}

thread_local! {
    /// The window of this app. Only the thread that draws it uses it.
    pub(crate) static CAPTURE: RefCell<Capture> = const { RefCell::new(Capture::new()) };
}
