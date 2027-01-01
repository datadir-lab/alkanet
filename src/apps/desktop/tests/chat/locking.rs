// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Locking the app through the screen. See ADR-0049.

use crate::app::{App, PASSPHRASE, ana_and_ben};
use crate::notes::say;
use alkanet_messaging_core::Habits;
use alkanet_messaging_ui::Hiding;
use rune::{Key, KeyEvent};

fn is_locked(app: &App) -> bool {
    let screen = &app.runtime.state;
    !screen.is_connected() && screen.locked && screen.chats.is_empty() && screen.me.is_empty()
}

fn unlock(app: &mut App) {
    app.fill("passphrase", PASSPHRASE);
    app.press("start");
    assert!(app.runtime.state.is_connected(), "{}", app.seen());
}

/// Pretends that nobody used the app for this long.
fn leave(app: &mut App, seconds: u64) {
    app.runtime.update(|screen, _| screen.used_at -= seconds);
}

/// What the window does regularly.
fn rest(app: &mut App) {
    app.runtime.update(|screen, _| {
        screen.rest();
    });
}

#[test]
fn a_locked_app_shows_and_keeps_nothing() {
    let (mut ana, mut ben) = ana_and_ben();
    say(&mut ben, &mut ana, "nobody else may read this");
    ana.fill("draft", "a secret that was not sent");
    ana.press("lock");
    assert!(is_locked(&ana), "{}", ana.seen());
    assert_eq!(ana.runtime.state.draft.text, "");
    assert!(ana.runtime.find("contact-0").is_none());
    ana.fill("passphrase", "seven quiet lantern");
    ana.press("start");
    assert!(is_locked(&ana), "a wrong passphrase opens nothing");
    ana.fill("passphrase", "s");
    ana.press("start");
    assert_eq!(ana.texts(), ["nobody else may read this"]);
}

/// It arrives as soon as the chats are open again.
#[test]
fn messages_wait_until_the_app_is_unlocked() {
    let (mut ana, mut ben) = ana_and_ben();
    ana.press("lock");
    ben.fill("draft", "while you were away");
    ben.press("send");
    unlock(&mut ana);
    ana.wait("the message", |screen| !screen.chats[0].messages.is_empty());
    assert_eq!(ana.texts(), ["while you were away"]);
}

#[test]
fn it_locks_after_a_pause() {
    let (mut ana, _ben) = ana_and_ben();
    leave(&mut ana, 1_000_000);
    rest(&mut ana);
    assert!(ana.runtime.state.is_connected(), "nobody asked for it");
    ana.press("me");
    ana.press("pause-short");
    leave(&mut ana, 200);
    rest(&mut ana);
    assert!(ana.runtime.state.is_connected(), "it is too early");
    leave(&mut ana, 200);
    rest(&mut ana);
    assert!(is_locked(&ana));
    unlock(&mut ana);
    let habits = ana.runtime.state.habits;
    assert_ne!(habits, Habits::default(), "the app remembers it");
}

/// A computer that slept for long wakes up with the chats on its screen.
#[test]
fn the_first_press_after_a_pause_locks() {
    let (mut ana, _ben) = ana_and_ben();
    ana.press("me");
    ana.press("pause-hour");
    ana.press("back");
    leave(&mut ana, 4_000);
    ana.press("about");
    assert!(is_locked(&ana), "{}", ana.seen());
    unlock(&mut ana);
    ana.press("draft");
    leave(&mut ana, 4_000);
    let key = Key::Text("x".to_owned());
    ana.runtime.key(KeyEvent::from(key));
    ana.draw();
    assert!(is_locked(&ana), "{}", ana.seen());
}

#[test]
fn whoever_types_is_not_interrupted() {
    let (mut ana, _ben) = ana_and_ben();
    ana.press("me");
    ana.press("pause-short");
    ana.press("back");
    ana.press("draft");
    for _ in 0..3 {
        leave(&mut ana, 200);
        ana.runtime
            .key(KeyEvent::from(Key::Text("word ".to_owned())));
        ana.draw();
    }
    assert_eq!(ana.runtime.state.draft.text, "word word word ");
}

#[test]
fn the_list_can_leave_out_what_was_written() {
    let (mut ana, mut ben) = ana_and_ben();
    say(&mut ben, &mut ana, "nobody else may read this");
    let is_in_list = |ana: &App| {
        let texts = ana.runtime.elements().into_iter();
        let shown = texts.filter_map(|element| element.text);
        shown.filter(|text| text.contains("nobody else")).count() > 0
    };
    ana.press("me");
    assert!(is_in_list(&ana));
    ana.press("hide-messages");
    assert!(!is_in_list(&ana));
}

/// Screen readers, magnifiers and remote help need to see the window. See ADR-0065.
#[test]
fn screenshots_can_be_allowed() {
    let (mut ana, _ben) = ana_and_ben();
    Hiding::Possible.pretend();
    ana.press("me");
    assert!(!ana.runtime.state.habits.allows_capture, "hidden at first");
    ana.press("hide-window");
    assert!(ana.runtime.state.habits.allows_capture);
    ana.press("lock");
    assert!(
        !ana.runtime.state.habits.allows_capture,
        "hidden while locked"
    );
    unlock(&mut ana);
    assert!(
        ana.runtime.state.habits.allows_capture,
        "the app remembers it"
    );
    ana.press("me");
    ana.press("hide-window");
    assert!(!ana.runtime.state.habits.allows_capture);
}

/// The app does not promise what the system cannot do. See ADR-0065.
#[test]
fn no_switch_where_the_system_cannot_hide_the_window() {
    let (mut ana, _ben) = ana_and_ben();
    Hiding::Impossible.pretend();
    ana.press("me");
    ana.draw();
    assert!(ana.runtime.find("hide-window").is_none());
}
