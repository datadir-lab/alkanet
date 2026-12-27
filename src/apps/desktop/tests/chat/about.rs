// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What can be chosen for one contact.

use crate::app::{App, ana_and_ben};
use alkanet_messaging_core::Standing;

#[test]
fn receipts_can_be_switched_off_for_one_contact() {
    let (mut ana, _ben) = ana_and_ben();
    let receipts = |app: &App| app.runtime.state.chats[0].receipts;
    assert!(receipts(&ana));
    ana.press("about");
    ana.press("receipts");
    assert!(!receipts(&ana));
    ana.press("receipts");
    assert!(receipts(&ana));
}

fn told(app: &App) -> Option<String> {
    app.runtime.state.chats[0].told.clone()
}

#[test]
fn a_name_is_told_and_taken_back_for_one_contact() {
    let (mut ana, mut ben) = ana_and_ben();
    ben.wait("they know each other", |screen| {
        screen.chats[0].standing == Standing::Confirmed
    });
    assert_eq!(told(&ana), Some(String::new()));
    ana.press("me");
    ana.replace("name", "Ana K.", |screen| &mut screen.name);
    ana.press("rename");
    assert_eq!(
        told(&ana),
        Some(String::new()),
        "a new name is told to nobody"
    );

    ana.press("about");
    ana.press("tell-name");
    assert_eq!(told(&ana), Some("Ana K.".to_owned()));
    ben.wait("Ben sees it", |screen| screen.chats[0].claimed == "Ana K.");
    assert_eq!(ben.runtime.state.chats[0].name, "Ana", "but his own stays");
    ana.press("hide-name");
    ben.wait("Ben's app forgot it", |screen| {
        screen.chats[0].claimed.is_empty()
    });
}
