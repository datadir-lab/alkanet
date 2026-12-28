// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Search, stars and labels through the screen. See ADR-0044.

use crate::app::{App, ana_and_ben, become_contacts, start_relay};
use crate::notes::say;
use alkanet_messaging_core::Label;

fn three() -> (App, App, App) {
    let relay = start_relay();
    let [mut ana, mut ben, mut eve] = ["Ana", "Ben", "Eve"].map(|name| App::start(name, &relay));
    become_contacts((&mut ana, "Ana"), (&mut ben, "Ben"));
    become_contacts((&mut ana, "Ana"), (&mut eve, "Eve"));
    (ana, ben, eve)
}

fn is_shown(app: &App, key: &str) -> bool {
    app.runtime.find(key).is_some()
}

fn open_name(app: &App) -> &str {
    &app.runtime.state.open_chat().expect("a chat is open").name
}

#[test]
fn a_word_leads_to_its_message() {
    let (mut ana, mut ben, _eve) = three();
    ana.choose("Ben");
    say(&mut ana, &mut ben, "the Lantern is green");
    for number in 0..12 {
        say(&mut ana, &mut ben, &format!("number {number}"));
    }
    ana.choose("Eve");
    ana.press("find");
    ana.fill("search", "lantern");
    assert!(!is_shown(&ana, "found-1"), "only one has it");
    ana.press("found-0");
    assert_eq!(open_name(&ana), "Ben");
    let state = &ana.runtime.state;
    let message = &state.open_chat().expect("it is open").messages[0];
    assert_eq!(state.found, Some(message.id));
    ana.press("stop-finding");
    assert_eq!(
        ana.runtime.state.finding.text.text, "",
        "nothing of it stays"
    );
}

#[test]
fn starred_messages_are_found_without_a_word() {
    let (mut ana, mut ben) = ana_and_ben();
    say(&mut ben, &mut ana, "the code is 4711");
    ana.press("find");
    ana.press("only-starred");
    assert!(is_shown(&ana, "found-nothing"));
    ana.press("more");
    ana.press("star");
    assert!(is_shown(&ana, "found-0"));
    assert!(is_shown(&ana, "starred"));
    assert!(!is_shown(&ben, "starred"), "Ben is not told");
}

#[test]
fn an_archived_chat_leaves_the_list_and_can_come_back() {
    let (mut ana, mut ben, _eve) = three();
    ana.open_from_list("Ben");
    ana.press("about");
    ana.press("archive");
    say(&mut ben, &mut ana, "are you there?");
    let chats = &ana.runtime.state.chats;
    let place = chats.iter().position(|chat| chat.name == "Ben");
    let place = format!("contact-{}", place.expect("the chat is kept"));
    assert!(
        !is_shown(&ana, &place),
        "a new message does not bring it back"
    );
    ana.press("archived");
    ana.press(&place);
    ana.press("about");
    ana.press("archive");
    let mut chats = ana.runtime.state.chats.iter();
    assert!(chats.all(|chat| !chat.labels.has(Label::Archived)));
}

/// Otherwise the mark would be gone before the person has seen it.
#[test]
fn a_chat_marked_as_unread_stays_so_until_it_is_opened() {
    let (mut ana, _ben, _eve) = three();
    ana.open_from_list("Ben");
    ana.press("about");
    ana.press("mark-unread");
    let is_marked = |ana: &App| {
        let mut chats = ana.runtime.state.chats.iter();
        chats.any(|chat| chat.labels.has(Label::Unread))
    };
    ana.runtime.state.refresh();
    assert!(is_marked(&ana));
    ana.open_from_list("Ben");
    assert!(!is_marked(&ana));
}

#[test]
fn both_people_see_how_long_messages_stay() {
    let (mut ana, mut ben) = ana_and_ben();
    ana.press("about");
    ana.press("life-week");
    ana.press("back");
    assert!(is_shown(&ana, "life"));
    ben.wait_for("life");
    say(&mut ana, &mut ben, "not for ever");
    for app in [&ana, &ben] {
        let chat = app.runtime.state.open_chat().expect("it is open");
        let last = chat.messages.last().expect("it is there");
        assert_ne!(last.notes.ends_at, 0);
    }
}
