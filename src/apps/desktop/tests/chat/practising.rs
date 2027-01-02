// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Trying the comparison of codes with a pretend person. See ADR-0031.

use crate::app::{App, ana_and_ben};
use alkanet_messaging_core::{Standing, Way};
use alkanet_messaging_ui::{Checked, Panel, Practice, Step};

/// The codes of the practice, as the pretend devices show them.
const YOURS: &str = "24680 13579 24680 13579 24680 13579";
const THEIRS: &str = "97531 86420 97531 86420 97531 86420";
const BETWEEN: &str = "55501 55502 55503 55504 55505 55506";

fn both_know_each_other() -> (App, App) {
    let (mut ana, mut ben) = ana_and_ben();
    for app in [&mut ana, &mut ben] {
        app.wait("they know each other", |screen| {
            screen.open_chat().map(|chat| chat.standing) == Some(Standing::Confirmed)
        });
    }
    (ana, ben)
}

fn contacts(app: &App) -> Vec<(String, Option<Checked>, Standing)> {
    let chats = app.runtime.state.chats.iter();
    chats
        .map(|chat| (chat.name.clone(), chat.checked, chat.standing))
        .collect()
}

fn practise(app: &mut App, code: &str) {
    app.replace("practice-code", code, |screen| &mut screen.practice_code);
    app.press("compare");
}

fn step_of(app: &App) -> Option<Step> {
    match app.runtime.state.panel {
        Panel::Practice(practice) => Some(practice.step),
        _ => None,
    }
}

#[test]
fn a_practice_from_the_chat_changes_no_contact() {
    let (mut ana, _ben) = both_know_each_other();
    let before = contacts(&ana);
    ana.press("about");
    ana.press("check");
    ana.press("practise");
    let step = Step::Start;
    let started = Panel::Practice(Practice {
        step,
        in_chat: true,
    });
    assert_eq!(ana.runtime.state.panel, started);
    assert!(ana.runtime.find("practice-banner").is_some());
    ana.press("practise-normal");
    practise(&mut ana, THEIRS);
    assert_eq!(step_of(&ana), Some(Step::Same));
    ana.press("practise-between");
    practise(&mut ana, BETWEEN);
    assert_eq!(step_of(&ana), Some(Step::Different { between: true }));
    ana.press("back");
    assert_eq!(
        ana.runtime.state.panel,
        Panel::HowToCheck,
        "back in the chat"
    );
    assert!(ana.runtime.state.code.text.is_empty(), "no practice digits");
    ana.draw();
    assert_eq!(contacts(&ana), before);
}

#[test]
fn a_practice_can_be_started_from_new_chat() {
    let (mut ana, _ben) = both_know_each_other();
    ana.press("new-chat");
    ana.press("practise");
    let step = Step::Start;
    let started = Panel::Practice(Practice {
        step,
        in_chat: false,
    });
    assert_eq!(ana.runtime.state.panel, started);
    ana.press("practise-normal");
    ana.press("done");
    assert_eq!(ana.runtime.state.panel, Panel::New);
}

/// Practice digits in a real check would show the warning about someone in between for a real contact.
#[test]
fn a_real_check_refuses_the_codes_of_the_practice() {
    let (mut ana, _ben) = both_know_each_other();
    ana.press("about");
    ana.press("check");
    ana.press("together");
    for code in [YOURS, THEIRS, BETWEEN] {
        ana.replace("their-code", code, |screen| &mut screen.code);
        ana.press("compare");
        assert!(
            ana.problem().contains("from the practice"),
            "{}",
            ana.problem()
        );
        assert_eq!(ana.runtime.state.panel, Panel::Check(Way::Together));
    }
    let chat = ana.runtime.state.open_chat();
    assert_eq!(chat.and_then(|chat| chat.checked), None);
}
