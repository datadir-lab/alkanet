// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Calls through the screen. See ADR-0069.

use crate::app::{App, ana_and_ben};
use crate::call_line::CallLine;
use alkanet_messaging_core::{Phase, Standing};
use alkanet_messaging_ui::tr;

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

/// Both allow calls, Ana rings and Ben answers, with the sound that `plan` gives him.
fn answered(plan: impl Fn(&CallLine)) -> (App, App) {
    let (mut ana, mut ben) = ana_and_ben();
    ana.call_line.meet(&ben.call_line);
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
    plan(&ben.call_line);
    ben.press("accept-call");
    (ana, ben)
}

fn running(app: &mut App) {
    app.wait("the answer", |screen| {
        screen.chats[0].call == Some(Phase::Running)
    });
}

/// The sound of this side flows. Its line starts on a thread of its own, after the screen shows the call.
fn flowing(app: &mut App) {
    let line = app.call_line.clone();
    app.wait("the sound", move |_| line.is_flowing());
}

/// The call is over on this screen, which says why.
fn ended_for(app: &mut App, why: &str) {
    app.wait("the end of the call", |screen| {
        screen.chats[0].call.is_none() && screen.problem.is_some()
    });
    assert_eq!(app.problem(), why);
    assert!(app.runtime.find("microphone-on").is_none());
}

/// The other side learns of the hang-up as of any other, and is told no reason.
fn hung_up_for(app: &mut App) {
    app.wait("the hang-up", |screen| screen.chats[0].call.is_none());
    assert_eq!(app.problem(), "");
}

#[test]
fn a_call_rings_is_answered_and_ends_on_both_screens() {
    let (mut ana, mut ben) = answered(|_| {});
    assert!(ben.runtime.find("microphone-on").is_some());
    running(&mut ana);
    flowing(&mut ana);
    flowing(&mut ben);
    ana.press("hang-up");
    assert_eq!(call(&ana), None);
    hung_up_for(&mut ben);
    assert_eq!(ana.problem(), "", "a hang-up is no problem");
}

#[test]
fn a_call_whose_relay_cannot_be_reached_ends_and_says_why() {
    let (mut ana, mut ben) = answered(CallLine::without_relay);
    ended_for(&mut ben, tr!("call.ended-relay"));
    assert_eq!(ben.call_line.joins(), 1);
    hung_up_for(&mut ana);
}

#[test]
fn a_call_without_microphone_or_speaker_ends_without_joining() {
    let (mut ana, mut ben) = answered(CallLine::without_sound);
    ended_for(&mut ben, tr!("call.ended-sound"));
    assert_eq!(ben.call_line.joins(), 0, "the relay is not joined");
    hung_up_for(&mut ana);
}

#[test]
fn a_call_whose_connection_breaks_ends_on_both_sides_without_a_reason() {
    let (mut ana, mut ben) = answered(|_| {});
    running(&mut ana);
    flowing(&mut ana);
    flowing(&mut ben);
    assert_eq!(ben.problem(), "");
    ben.call_line.break_line();
    hung_up_for(&mut ben);
    hung_up_for(&mut ana);
    assert!(ben.runtime.find("microphone-on").is_none());
}
