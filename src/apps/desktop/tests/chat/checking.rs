// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Comparing codes on the screen. See ADR-0031.

use crate::app::{App, ana_and_ben};
use alkanet_messaging_core::{Standing, Way};
use alkanet_messaging_ui::{Checked, Panel};

fn wait_for_both(ana: &mut App, ben: &mut App) {
    for app in [ana, ben] {
        app.wait("they know each other", |screen| {
            screen.open_chat().map(|chat| chat.standing) == Some(Standing::Confirmed)
        });
    }
}

fn start(app: &mut App, way: &str) -> String {
    app.press("about");
    app.press("check");
    app.press(way);
    app.runtime.state.own_code.digits.clone()
}

fn enter(app: &mut App, code: &str) {
    app.replace("their-code", code, |screen| &mut screen.code);
    app.press("compare");
}

fn checked(app: &App) -> Option<Checked> {
    app.runtime.state.open_chat().and_then(|chat| chat.checked)
}

#[test]
fn people_are_led_through_the_comparison() {
    let (mut ana, mut ben) = ana_and_ben();
    wait_for_both(&mut ana, &mut ben);
    assert!(ana.runtime.find("checked").is_some(), "it says not checked");
    let of_ana = start(&mut ana, "call");
    let of_ben = start(&mut ben, "call");
    enter(&mut ana, &of_ben);
    enter(&mut ben, &of_ana);
    let (way, days) = (Way::Call, 0);
    assert_eq!(checked(&ana), Some(Checked { way, days }));
    assert_eq!(checked(&ben), Some(Checked { way, days }));
    assert_eq!(ana.runtime.state.panel, Panel::Chat);

    start(&mut ana, "together");
    enter(&mut ana, &of_ben);
    let way = Way::Together;
    assert_eq!(checked(&ana), Some(Checked { way, days }));
}

/// In a study, 12 of 20 people pressed "verified" without comparing. Here is nothing to press.
#[test]
fn nothing_can_be_confirmed_without_the_code() {
    let (mut ana, mut ben) = ana_and_ben();
    wait_for_both(&mut ana, &mut ben);
    let own = start(&mut ana, "together");
    for (code, problem) in [("", "30 digits"), (&own, "your own code")] {
        enter(&mut ana, code);
        assert!(ana.problem().contains(problem), "{}", ana.problem());
    }
    enter(&mut ana, &"12345".repeat(6));
    assert_eq!(ana.runtime.state.panel, Panel::Different(Way::Together));
    assert!(ana.runtime.find("different").is_some());
    ana.press("again");
    ana.press("done");
    assert_eq!(checked(&ana), None);
}

#[test]
fn a_code_that_was_sent_in_the_chat_is_refused() {
    let (mut ana, mut ben) = ana_and_ben();
    wait_for_both(&mut ana, &mut ben);
    let of_ben = start(&mut ben, "call");
    ben.press("done");
    ben.fill("draft", &format!("my code is {of_ben}"));
    ben.press("send");
    ana.wait("Ana has the code", |screen| {
        screen.chats[0].messages.len() == 1
    });
    start(&mut ana, "call");
    enter(&mut ana, &of_ben);
    assert!(ana.problem().contains("proves nothing"));
    assert_eq!(checked(&ana), None);
}

/// Over a video call a picture is as easy to copy as the digits, so only people together see one.
#[test]
fn the_code_to_scan_is_shown_only_together() {
    let (mut ana, mut ben) = ana_and_ben();
    wait_for_both(&mut ana, &mut ben);
    start(&mut ana, "together");
    assert!(ana.runtime.find("scan-code").is_some(), "a picture to scan");
    assert!(ana.runtime.find("own-code").is_some(), "and the digits");
    ana.press("done");
    start(&mut ana, "call");
    assert!(
        ana.runtime.find("scan-code").is_none(),
        "no picture in a call"
    );
    assert!(ana.runtime.find("own-code").is_some());
}
