// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Two desktop apps without windows, talking through a real relay on this computer.

mod about;
mod app;
mod call_line;
mod calls;
mod checking;
mod folder;
mod forms;
mod forwarding;
mod introducing;
mod joining;
mod keeping;
mod keychain;
mod list;
mod locking;
mod meeting;
mod notes;
mod once;
mod passphrase;
#[path = "../shared/photo.rs"]
mod photo;
mod pictures;
mod practising;
mod public;
mod relay;
mod sharing;
mod strangers;
mod voice;

use alkanet_messaging_core::State;
use alkanet_messaging_ui::Panel;
use alkanet_routes_core::Mode;
use app::{App, Folder, PASSPHRASE, ana_and_ben, nowhere};
use rune::{Key, KeyEvent};

#[test]
fn two_people_chat_through_the_screen() {
    let (mut ana, mut ben) = ana_and_ben();
    ben.fill("draft", "Hello Ana! 🌿");
    ben.press("send");
    assert_eq!(ben.runtime.state.draft.text, "", "the field is empty again");
    ana.wait("Ben's message", |screen| {
        !screen.chats[0].messages.is_empty()
    });
    assert_eq!(ana.texts(), ["Hello Ana! 🌿"]);

    ana.fill("draft", "Hi Ben");
    ana.runtime.key(KeyEvent::from(Key::Enter));
    ana.draw();
    ben.wait("Ana's answer", |screen| screen.chats[0].messages.len() == 2);
    assert_eq!(ben.texts(), ["Hello Ana! 🌿", "Hi Ben"]);
    assert!(
        ben.runtime.find("message-1").is_some(),
        "it is on the screen"
    );
}

#[test]
fn a_damaged_invite_is_explained_and_nothing_is_lost() {
    let mut ben = App::start("Ben", &nowhere());
    ben.press("new-chat");
    ben.press("use-invite");
    ben.fill("contact-name", "Ana");
    ben.fill("invite-field", "alkanet:abc");
    ben.press("add");
    assert!(ben.problem().contains("not a complete invite"));
    assert_eq!(ben.runtime.state.contact_name.text, "Ana");
    assert!(ben.runtime.find("problem-invite-field").is_some());
}

#[test]
fn chats_are_locked_after_closing_and_deleted_chats_stay_away() {
    let (ana, mut ben) = ana_and_ben();
    ben.fill("draft", "remember this");
    ben.press("send");

    let mut ben = ben.restart();
    assert!(ben.runtime.find("name").is_none(), "only the passphrase");
    ben.fill("passphrase", "seven quiet lantern");
    ben.press("start");
    assert!(ben.problem().contains("does not open"), "{}", ben.seen());
    ben.fill("passphrase", "s");
    ben.press("start");
    assert!(ben.runtime.state.is_connected(), "{}", ben.seen());
    assert!(ben.runtime.state.passphrase.is_empty());
    assert_eq!(ben.texts(), ["remember this"]);

    ben.press("about");
    ben.press("delete");
    ben.press("done");
    assert_eq!(ben.texts(), ["remember this"], "nothing was confirmed");
    ben.press("about");
    ben.press("delete");
    ben.press("confirm-delete");
    assert_eq!(ben.runtime.state.chats, []);
    let mut ben = ben.restart();
    ben.fill("passphrase", PASSPHRASE);
    ben.press("start");
    assert!(ben.runtime.state.is_connected() && ben.runtime.state.chats.is_empty());
    drop(ana);
}

#[test]
fn a_new_passphrase_is_long_and_typed_twice() {
    let mut app = App::open(Folder::new());
    app.press("with-relay");
    app.fill("name", "Ana");
    app.fill("relay", "127.0.0.1:1");
    app.press("start");
    assert!(app.problem().contains("not complete"), "{}", app.seen());
    let key = &nowhere()["127.0.0.1:1".len()..];
    app.fill("relay", key);
    app.fill("passphrase", "too short");
    assert!(app.problem().contains("12 characters"), "{}", app.seen());
    app.fill("passphrase", " but longer");
    app.fill("repeated", "too short");
    assert!(app.problem().contains("different"), "{}", app.seen());
    app.press("start");
    assert!(!app.runtime.state.is_connected());
    app.fill("repeated", " but longer");
    assert_eq!(app.problem(), "");
    app.press("start");
    assert!(app.runtime.state.is_connected());
}

/// More protection applies at once, and less only after a question.
#[test]
fn leaving_tor_needs_a_confirmation() {
    let (_ana, mut ben) = ana_and_ben();
    let mode = |app: &App| app.runtime.state.chats[0].mode;
    assert_eq!(mode(&ben), Mode::Fast);
    ben.press("about");
    ben.press("mode");
    assert_eq!(mode(&ben), Mode::Private);
    assert!(
        ben.runtime.find("waiting").is_some(),
        "the relay has no onion address"
    );
    ben.fill("draft", "only over Tor");
    ben.press("send");

    ben.press("about");
    ben.press("mode");
    assert_eq!(ben.runtime.state.panel, Panel::Direct);
    assert_eq!(mode(&ben), Mode::Private, "nothing was confirmed");
    ben.press("done");
    assert_eq!(mode(&ben), Mode::Private);
    ben.press("about");
    ben.press("mode");
    ben.press("confirm-direct");
    assert_eq!(mode(&ben), Mode::Fast);
    assert!(ben.runtime.find("waiting").is_none());
    let state = ben.runtime.state.chats[0].messages[0].state;
    assert_eq!(state, State::Waiting, "it keeps its protection");
}
