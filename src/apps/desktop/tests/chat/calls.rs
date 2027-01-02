// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Calls through the screen. See ADR-0069.

use crate::app::{App, ana_and_ben};
use alkanet_messaging_core::{Phase, Standing};

fn calls(app: &App) -> bool {
    app.runtime.state.chats[0].calls
}

fn confirmed(app: &mut App) {
    app.wait("they know each other", |screen| {
        screen.chats[0].standing == Standing::Confirmed
    });
}

#[test]
fn calls_are_switched_on_for_one_contact_with_a_warning() {
    let (mut ana, _ben) = ana_and_ben();
    confirmed(&mut ana);
    assert!(!calls(&ana), "calls are off until allowed");
    assert!(ana.runtime.find("call").is_none(), "no button to ring");
    ana.press("about");
    assert!(ana.runtime.find("calls-warning").is_some());
    ana.press("calls");
    assert!(calls(&ana));
    ana.press("calls");
    assert!(!calls(&ana));
}

fn call(app: &App) -> Option<Phase> {
    app.runtime.state.chats[0].call
}

#[test]
fn a_call_rings_is_answered_and_ends_on_both_screens() {
    let (mut ana, mut ben) = ana_and_ben();
    confirmed(&mut ana);
    confirmed(&mut ben);
    for app in [&mut ana, &mut ben] {
        app.press("about");
        app.press("calls");
        app.press("back");
    }
    ana.press("call");
    assert_eq!(call(&ana), Some(Phase::Calling), "{}", ana.seen());
    ben.wait_for("ringing");
    assert!(
        ben.runtime.find("microphone-on").is_none(),
        "ringing does not listen"
    );
    ben.press("accept-call");
    assert!(ben.runtime.find("microphone-on").is_some());
    ana.wait("the answer", |screen| {
        screen.chats[0].call == Some(Phase::Running)
    });
    ana.press("hang-up");
    assert_eq!(call(&ana), None);
    ben.wait("the hang-up", |screen| screen.chats[0].call.is_none());
}
