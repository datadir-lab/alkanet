// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Both practices, with a backend that fails the test as soon as anything but the clock is asked.

use super::{BETWEEN, Practice, Step, THEIRS, YOURS, is_practice_code};
use crate::inputs::Input;
use crate::screen::{Panel, Screen};
use crate::tr;
use rune::{Env, Key, KeyEvent, Runtime, TextEdit};

#[path = "panicking_tests.rs"]
mod panicking;
#[path = "panicking_parts_tests.rs"]
mod panicking_parts;

const WIDE: (f32, f32) = (1000.0, 800.0);
const NARROW: (f32, f32) = (640.0, 800.0);

struct App(Box<Runtime<Screen>>, (f32, f32));

impl App {
    fn new(window: (f32, f32)) -> Self {
        let connect: crate::Connect = Box::new(|_| Ok(Box::new(panicking::Panicking)));
        let mut screen = Screen::new(connect, false, 8);
        screen.backend = Some(Box::new(panicking::Panicking));
        let env = Env::new(true, 1.0);
        Self(
            Box::new(Runtime::new(screen, crate::view, window, env)),
            window,
        )
    }

    fn draw(&mut self) {
        for _ in 0..10 {
            self.0.frame(1.0 / 30.0);
        }
    }

    fn at(&mut self, key: &str) -> Option<(f32, f32)> {
        self.draw();
        self.0.find(key)
    }

    fn press(&mut self, key: &str) {
        let (x, y) = self
            .at(key)
            .unwrap_or_else(|| panic!("`{key}` is not on the screen"));
        assert!(
            x < self.1.0 && y < self.1.1,
            "`{key}` is outside the window"
        );
        self.0.pointer_down(x, y);
        self.0.pointer_up(x, y);
        self.draw();
    }

    fn enter(&mut self, code: &str) {
        self.0
            .update(|screen, _| screen.practice_code = TextEdit::default());
        self.press("practice-code");
        self.0.key(KeyEvent::from(Key::Text(code.to_owned())));
        self.press("compare");
    }

    fn step(&self) -> Option<Step> {
        match self.0.state.panel {
            Panel::Practice(practice) => Some(practice.step),
            _ => None,
        }
    }

    fn problem(&self) -> String {
        self.0
            .state
            .problem_of(Input::PracticeCode)
            .unwrap_or_default()
    }
}

#[test]
fn a_practice_refuses_codes_like_a_check() {
    let mut app = App::new(WIDE);
    app.press("practise");
    assert_eq!(app.step(), Some(Step::Start));
    assert!(
        app.at("practice-banner").is_some(),
        "it says that it is a practice"
    );
    app.press("practise-normal");
    assert!(
        app.at("scan-code").is_none(),
        "no picture that a scanner could take for real"
    );
    app.enter("12345");
    assert_eq!(app.problem(), tr!("code.incomplete"));
    app.enter(YOURS);
    assert_eq!(app.problem(), tr!("code.own"));
}

#[test]
fn a_normal_practice_needs_the_right_code_and_reaches_no_real_check() {
    let mut app = App::new(WIDE);
    app.press("practise");
    app.press("practise-normal");
    app.enter(&THEIRS.replacen('9', "8", 1));
    assert_eq!(app.step(), Some(Step::Different { between: false }));
    assert!(app.at("different").is_some(), "the real warning");
    app.press("practise-normal");
    app.enter("97531 86420 97531 86420 97531 86420");
    assert_eq!(app.step(), Some(Step::Same));
    assert!(
        app.0.state.code.text.is_empty(),
        "nothing reaches a real check"
    );
    app.press("done");
    assert_eq!(app.0.state.panel, Panel::New);
}

#[test]
fn someone_in_between_leads_to_the_real_warning() {
    let mut app = App::new(WIDE);
    app.press("practise");
    app.press("practise-between");
    app.enter(BETWEEN);
    assert_eq!(app.step(), Some(Step::Different { between: true }));
    assert!(app.at("different").is_some());
    app.press("again");
    assert_eq!(app.step(), Some(Step::Check { between: true }));
    app.press("back");
    assert_eq!(app.0.state.panel, Panel::New, "back to where it started");
}

#[test]
fn the_two_devices_are_side_by_side_unless_the_window_is_narrow() {
    for (window, side_by_side) in [(WIDE, true), (NARROW, false)] {
        let mut app = App::new(window);
        let in_chat = false;
        let step = Step::Check { between: false };
        app.0
            .update(|screen, _| screen.panel = Panel::Practice(Practice { step, in_chat }));
        let yours = app.at("practice-yours").expect("our pretend device");
        let theirs = app.at("practice-theirs").expect("their pretend device");
        assert_eq!((yours.1 - theirs.1).abs() < 1.0, side_by_side, "{window:?}");
    }
}

#[test]
fn the_practice_codes_are_recognised_in_any_grouping() {
    for code in [YOURS, THEIRS, BETWEEN] {
        assert!(is_practice_code(code));
        assert!(is_practice_code(&crate::checking::in_groups(code)));
    }
    assert!(!is_practice_code(&"12345".repeat(6)));
}
