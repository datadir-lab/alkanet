// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Reactions, answers and changes through the screen. See ADR-0043.

use crate::app::{App, ana_and_ben, become_contacts, start_relay};
use alkanet_messaging_core::Message;

fn first(app: &App) -> &Message {
    let chat = app.runtime.state.open_chat().expect("a chat is open");
    chat.messages.first().expect("there is a message")
}

pub fn say(from: &mut App, to: &mut App, text: &str) {
    from.fill("draft", text);
    from.press("send");
    let count = from.texts().len();
    to.wait("the message", |screen| {
        let chat = screen.open_chat();
        chat.is_some_and(|chat| chat.messages.len() == count)
    });
}

#[test]
fn people_react_and_answer() {
    let (mut ana, mut ben) = ana_and_ben();
    say(&mut ben, &mut ana, "at six?");
    ana.press("more");
    ana.press("reaction-0");
    assert!(ana.runtime.find("menu").is_none(), "it closes");
    ben.wait_for("reactions");
    assert_eq!(first(&ben).notes.theirs, "👍");
    ana.press("more");
    ana.press("reply");
    assert!(ana.runtime.find("purpose").is_some());
    say(&mut ana, &mut ben, "seven is better");
    assert!(ana.runtime.find("purpose").is_none());
    assert!(ben.runtime.find("quote").is_some());
    ben.press("quote");
    assert_eq!(
        ben.runtime.state.found,
        Some(first(&ben).id),
        "it leads there"
    );
    assert_eq!(ben.texts(), ["at six?", "seven is better"]);
}

#[test]
fn our_message_can_be_changed_and_taken_back() {
    let (mut ana, mut ben) = ana_and_ben();
    say(&mut ben, &mut ana, "at six");
    ana.press("more");
    assert!(ana.runtime.find("change").is_none(), "it is Ben's");
    assert!(ana.runtime.find("take-back").is_none());
    ben.press("more");
    ben.press("change");
    assert_eq!(ben.runtime.state.draft.text, "at six");
    ben.fill("draft", " or seven");
    ben.press("send");
    ana.wait_for("changed");
    assert!(first(&ana).text.contains("or seven"));
    ben.press("more");
    ben.press("take-back");
    ana.wait_for("gone");
    assert_eq!(
        (ana.texts(), ben.texts()),
        (vec![String::new()], vec![String::new()])
    );
}

/// Otherwise an answer or a changed text reaches the wrong person.
#[test]
fn what_was_meant_for_one_chat_stays_out_of_others() {
    let relay = start_relay();
    let [mut ana, mut ben, mut eve] = ["Ana", "Ben", "Eve"].map(|name| App::start(name, &relay));
    become_contacts((&mut ana, "Ana"), (&mut ben, "Ben"));
    become_contacts((&mut ana, "Ana"), (&mut eve, "Eve"));
    ana.choose("Ben");
    say(&mut ana, &mut ben, "only for Ben");
    ana.press("more");
    ana.press("change");
    ana.open_from_list("Eve");
    assert_eq!(ana.runtime.state.draft.text, "");
    assert_eq!(ana.runtime.state.purpose, None);
}
