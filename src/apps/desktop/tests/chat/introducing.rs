// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Eve introduces Ana and Ben, each with a running app and a real relay. See ADR-0037.

use crate::app::{App, become_contacts, start_relay};
use alkanet_messaging_core::Standing;
use alkanet_messaging_ui::{Panel, Screen};

fn has_suggestion(screen: &Screen) -> bool {
    screen.chats.iter().any(|chat| !chat.suggestions.is_empty())
}

fn ask_both(eve: &mut App) {
    eve.choose("Ana");
    eve.press("about");
    eve.press("introduce");
    let ben = eve
        .runtime
        .state
        .chats
        .iter()
        .position(|chat| chat.name == "Ben");
    eve.press(&format!("introduce-{}", ben.expect("Ben is known")));
    eve.press("send-introduction");
    assert!(
        eve.runtime.find("problem-first-name").is_some(),
        "{}",
        eve.seen()
    );
    eve.fill("first-name", "Ana of the garden");
    eve.fill("second-name", "Ben of the choir");
    eve.press("send-introduction");
    assert_eq!(eve.runtime.state.panel, Panel::Chat, "{}", eve.problem());
}

#[test]
fn a_friend_introduces_two_people() {
    let relay = start_relay();
    let [mut ana, mut ben, mut eve] = ["Ana", "Ben", "Eve"].map(|name| App::start(name, &relay));
    become_contacts((&mut eve, "Eve"), (&mut ana, "Ana"));
    become_contacts((&mut eve, "Eve"), (&mut ben, "Ben"));
    ask_both(&mut eve);

    ana.wait("Ana is asked", has_suggestion);
    ana.press("suggestion-0");
    assert_eq!(ana.runtime.state.contact_name.text, "Ben of the choir");
    assert!(
        ana.runtime.find("own-name").is_none(),
        "it could not be told yet"
    );
    ana.press("meet");
    ben.wait("Ben is asked", has_suggestion);
    ben.press("suggestion-0");
    ben.press("meet");
    assert_eq!(ben.problem(), "");
    assert_eq!(ben.runtime.state.chats.len(), 2);

    ana.wait("Ben's request", |screen| screen.chats.len() == 2);
    ana.choose("Ben of the choir");
    assert!(ana.runtime.find("origin").is_some());
    ana.press("allow");
    ben.choose("Ana of the garden");
    ben.wait("Ana's account", |screen| {
        screen
            .open_chat()
            .is_some_and(|chat| chat.standing == Standing::Confirmed)
    });
    for app in [&ana, &ben] {
        let chat = app.runtime.state.open_chat().unwrap();
        assert_eq!(chat.checked, None);
        assert!(app.runtime.find("origin").is_some(), "{}", app.seen());
    }
    ana.fill("draft", "Hello Ben");
    ana.press("send");
    ben.wait("the message", |screen| {
        screen
            .open_chat()
            .is_some_and(|chat| chat.messages.len() == 1)
    });
}
