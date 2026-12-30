// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A new passphrase through the screen. See ADR-0059.

use crate::app::{App, PASSPHRASE, ana_and_ben};
use crate::notes::say;
use alkanet_messaging_ui::{Change, Input};

const NEW: &str = "eleven green kites";

fn ask(app: &mut App, current: &str, new: &str, repeated: &str) {
    app.runtime.update(|screen, _| {
        for secret in [
            &mut screen.current,
            &mut screen.passphrase,
            &mut screen.repeated,
        ] {
            secret.clear();
        }
    });
    app.fill("current-passphrase", current);
    app.fill("passphrase", new);
    app.fill("repeated", repeated);
    app.press("change");
}

#[test]
fn a_new_passphrase_is_checked_before_anything_is_written() {
    let (mut ana, mut ben) = ana_and_ben();
    say(&mut ben, &mut ana, "still here after the change");
    ana.press("me");
    ana.press("change-passphrase");
    ask(&mut ana, PASSPHRASE, "too short", "too short");
    assert!(ana.problem().contains("too short"), "{}", ana.problem());
    ask(&mut ana, PASSPHRASE, NEW, "eleven green kitez");
    assert!(ana.problem().contains("different"), "{}", ana.problem());
    assert_eq!(ana.runtime.state.change, None, "nothing started");
    ask(&mut ana, "not the passphrase", NEW, NEW);
    ana.wait("a refusal", |screen| {
        screen.change.is_none() && screen.problem_of(Input::Current).is_some()
    });
    ask(&mut ana, PASSPHRASE, NEW, NEW);
    ana.wait("the change", |screen| screen.change == Some(Change::Done));
    assert!(ana.runtime.state.current.is_empty() && ana.runtime.state.passphrase.is_empty());
    ana.press("change-done");
    ana.press("lock");
    ana.fill("passphrase", PASSPHRASE);
    ana.press("start");
    assert!(
        !ana.runtime.state.is_connected(),
        "the old passphrase opens nothing"
    );
    ana.runtime.update(|screen, _| screen.passphrase.clear());
    ana.fill("passphrase", NEW);
    ana.press("start");
    assert!(ana.runtime.state.is_connected(), "{}", ana.seen());
    assert_eq!(ana.texts(), ["still here after the change"]);
}

#[test]
fn the_app_does_not_lock_while_chats_get_new_keys() {
    let (mut ana, _ben) = ana_and_ben();
    ana.runtime
        .update(|screen, _| screen.change = Some(Change::Running(1, 3)));
    ana.runtime.update(|screen, _| screen.lock());
    assert!(ana.runtime.state.is_connected(), "still open");
    assert!(!ana.problem().is_empty(), "says why");
    ana.runtime
        .update(|screen, _| screen.change = Some(Change::Done));
    ana.runtime.update(|screen, _| screen.lock());
    assert!(!ana.runtime.state.is_connected(), "locks once done");
}
