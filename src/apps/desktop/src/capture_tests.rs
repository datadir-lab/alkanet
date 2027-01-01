// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The window stays out of screenshots unless the person allows them. See ADR-0065.

use crate::capture::Capture;
use crate::pretended::Pretended;
use alkanet_messaging_core::Habits;
use alkanet_messaging_ui::{Backend, Refusal, Screen, Start};
use rune::WindowHandle;

fn screen(allows_capture: bool) -> Screen {
    let connect = Box::new(move |_: &Start<'_>| -> Result<Box<dyn Backend>, Refusal> {
        Ok(Box::new(Pretended {
            allows_capture,
            ..Pretended::default()
        }))
    });
    Screen::new(connect, true, 12)
}

fn opened() -> Capture {
    let mut capture = Capture::new();
    capture.opened(&WindowHandle::new("main"));
    capture
}

#[test]
fn the_window_is_hidden_from_screenshots_before_it_is_shown() {
    let window = crate::window(screen(true));
    assert_eq!(window.exclude_from_capture, Some(true));
    let mut capture = opened();
    let locked = screen(true);
    assert_eq!(capture.change(&locked), None, "the choice is not known yet");
}

#[test]
fn the_choice_of_the_person_reaches_the_window() {
    let mut screen = screen(true);
    let _ = screen.enter();
    screen.refresh();
    let mut capture = opened();
    assert_eq!(capture.change(&screen), Some(false));
    assert_eq!(capture.change(&screen), None, "it is asked once");
    screen.habits = Habits {
        allows_capture: false,
        ..screen.habits
    };
    assert_eq!(capture.change(&screen), Some(true));
}

#[test]
fn a_locked_app_hides_the_window_again() {
    let mut screen = screen(true);
    let _ = screen.enter();
    screen.refresh();
    let mut capture = opened();
    assert_eq!(capture.change(&screen), Some(false));
    screen.lock();
    assert_eq!(capture.change(&screen), Some(true));
}

#[test]
fn nothing_is_asked_before_the_window_exists() {
    let mut screen = screen(true);
    let _ = screen.enter();
    screen.refresh();
    let mut capture = Capture::new();
    assert_eq!(capture.change(&screen), None);
    capture.opened(&WindowHandle::new("main"));
    assert_eq!(capture.change(&screen), Some(false));
}
