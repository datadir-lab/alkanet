// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! How forms help people to fill them in. See ADR-0035.

use crate::app::{App, Folder, PASSPHRASE, nowhere};
use alkanet_messaging_ui::Input;
use rune::{Key, KeyEvent};

const FIRST: [&str; 4] = ["name", "relay", "passphrase", "repeated"];

fn rect(app: &App, key: &str) -> Option<[f32; 4]> {
    let elements = app.runtime.elements();
    let found = elements
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key));
    found.map(|element| element.rect)
}

/// The form for people who know a relay, which is one press away.
fn with_relay(mut app: App) -> App {
    app.press("with-relay");
    app
}

fn focused(app: &App) -> Option<String> {
    let elements = app.runtime.elements();
    elements.into_iter().find(|element| element.focused)?.key
}

#[test]
fn every_empty_field_is_explained_right_below_it() {
    let mut app = with_relay(App::open(Folder::new()));
    app.draw();
    for field in FIRST {
        assert_eq!(
            rect(&app, &format!("problem-{field}")),
            None,
            "nobody tried yet"
        );
    }
    app.press("start");
    assert!(!app.runtime.state.is_connected());
    for field in FIRST {
        let [_, top, _, height] = rect(&app, field).unwrap();
        let [_, problem, ..] = rect(&app, &format!("problem-{field}")).unwrap();
        let gap = problem - (top + height);
        assert!((0.0..30.0).contains(&gap), "{field}: {gap}");
    }
}

#[test]
fn the_first_wrong_field_is_ready_for_typing() {
    let mut app = with_relay(App::open(Folder::new()));
    app.fill("name", "Ana");
    app.press("start");
    assert_eq!(focused(&app).as_deref(), Some("relay"));
    app.runtime.key(KeyEvent::from(Key::Text(nowhere())));
    app.draw();
    assert_eq!(app.runtime.state.relay.text, nowhere());
}

#[test]
fn a_problem_goes_away_as_soon_as_it_is_fixed() {
    let mut app = with_relay(App::open(Folder::new()));
    app.press("start");
    app.fill("name", "A");
    assert_eq!(app.runtime.state.problem_of(Input::Name), None);
    assert!(app.runtime.state.problem_of(Input::Relay).is_some());
    app.replace("name", "", |screen| &mut screen.name);
    assert!(app.runtime.state.problem_of(Input::Name).is_some());
}

#[test]
fn explanations_open_and_close_without_a_pointer() {
    let mut app = with_relay(App::open(Folder::new()));
    app.press("help-relay");
    assert_eq!(app.runtime.state.tip, Some(Input::Relay));
    app.runtime.key(KeyEvent::from(Key::Escape));
    app.draw();
    assert_eq!(app.runtime.state.tip, None);
    app.press("help-passphrase");
    app.press("name");
    assert_eq!(
        app.runtime.state.tip, None,
        "it is in the way of the next field"
    );
}

#[test]
fn a_passphrase_can_be_looked_at() {
    let mut app = with_relay(App::open(Folder::new()));
    app.fill("passphrase", PASSPHRASE);
    app.press("reveal-passphrase");
    let screen = &app.runtime.state;
    assert!(screen.passphrase.is_revealed() && screen.repeated.is_revealed());
    app.press("reveal-passphrase");
    assert!(!app.runtime.state.passphrase.is_revealed());
}

/// The sizes of a small phone, the smallest window, a usual one, and a large monitor.
#[test]
fn the_first_screen_fits_small_and_large_windows() {
    for window in [
        (360.0, 640.0),
        (640.0, 420.0),
        (920.0, 620.0),
        (2560.0, 1400.0),
    ] {
        let mut app = with_relay(App::open_with(Folder::new(), window));
        app.press("start");
        let [_, top, ..] = rect(&app, "name").unwrap();
        assert!(
            (0.0..window.1).contains(&top),
            "{window:?}: the first problem is at {top}"
        );
        let mut above = f32::MIN;
        for field in FIRST {
            let [left, top, width, _] = rect(&app, field).unwrap();
            assert!(
                left >= 16.0 && left + width <= window.0 - 16.0,
                "{field}, {window:?}"
            );
            assert!(
                (200.0..=440.0).contains(&width),
                "{field}, {window:?}: {width}"
            );
            assert!(top > above, "one below the other");
            above = top;
        }
        app.fill("name", "Ana");
        app.fill("relay", &nowhere());
        app.fill("passphrase", PASSPHRASE);
        app.fill("repeated", PASSPHRASE);
        app.press("start");
        assert!(
            app.runtime.state.is_connected(),
            "{window:?}: {}",
            app.problem()
        );
    }
}
