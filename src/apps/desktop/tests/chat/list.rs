// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The list of chats. See ADR-0039.

use crate::app::{App, ana_and_ben, become_contacts, start_relay};
use alkanet_messaging_core::State;
use alkanet_messaging_ui::Panel;

fn unread(app: &App, name: &str) -> usize {
    let chats = &app.runtime.state.chats;
    let chat = chats.iter().find(|chat| chat.name == name);
    chat.expect("they are in the list").unread
}

fn write(app: &mut App, to: &str, text: &str) {
    app.choose(to);
    app.fill("draft", text);
    app.press("send");
}

#[test]
fn new_messages_are_counted_and_the_latest_chat_is_first() {
    let relay = start_relay();
    let [mut ana, mut ben, mut eve] = ["Ana", "Ben", "Eve"].map(|name| App::start(name, &relay));
    become_contacts((&mut ana, "Ana"), (&mut ben, "Ben"));
    become_contacts((&mut ana, "Ana"), (&mut eve, "Eve"));
    write(&mut ana, "Ben", "hello Ben");
    write(&mut ana, "Eve", "hello Eve");
    write(&mut ben, "Ana", "one");
    ana.wait("the first message", |screen| {
        screen.chats.iter().any(|chat| chat.unread == 1)
    });
    assert_eq!((unread(&ana, "Ben"), unread(&ana, "Eve")), (1, 0));
    ana.press("contact-0");
    let open = ana.runtime.state.open_chat().unwrap();
    assert_eq!((open.name.as_str(), open.unread), ("Ben", 0));
    ana.runtime.state.refresh();
    assert_eq!(unread(&ana, "Ben"), 0, "the app remembers it");
}

/// Otherwise something could arrive while nobody looks, and never be pointed out.
#[test]
fn messages_stay_new_while_the_window_is_in_the_background() {
    let (mut ana, mut ben) = ana_and_ben();
    ana.runtime.update(|screen, _| screen.set_focused(false));
    write(&mut ben, "Ana", "are you there?");
    ana.wait("the message", |screen| screen.chats[0].messages.len() == 1);
    assert_eq!(
        ana.runtime.state.chats[0].messages[0].state,
        State::Received
    );
    assert_eq!(unread(&ana, "Ben"), 1);
    ana.runtime.update(|screen, _| screen.set_focused(true));
    assert_eq!(unread(&ana, "Ben"), 0);
}

#[test]
fn the_arrow_leads_back_step_by_step() {
    let (mut ana, _ben) = ana_and_ben();
    ana.press("about");
    ana.press("delete");
    ana.press("back");
    assert_eq!(ana.runtime.state.panel, Panel::About);
    ana.press("back");
    assert_eq!(ana.runtime.state.panel, Panel::Chat);
    ana.press("new-chat");
    ana.press("invite");
    ana.press("back");
    assert_eq!(ana.runtime.state.panel, Panel::New);
}
