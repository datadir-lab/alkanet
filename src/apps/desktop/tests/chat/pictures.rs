// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Pictures through the screen. See ADR-0041.

use crate::app::{App, ana_and_ben, become_contacts, start_relay};
use crate::photo::{SECRET, holds, photo};
use alkanet_messaging_ui::{Panel, Screen, tr};
use rune::Runtime;

fn pictures(app: &App) -> Vec<Vec<u8>> {
    let chat = app.runtime.state.open_chat();
    let messages = chat.into_iter().flat_map(|chat| &chat.messages);
    let pictures = messages.filter_map(|message| Some((message, message.attachment.as_ref()?)));
    let state = &app.runtime.state;
    pictures
        .filter_map(|(message, _)| state.bytes(message))
        .collect()
}

#[test]
fn a_picture_is_seen_before_it_is_sent_and_then_by_both() {
    let (mut ana, mut ben) = ana_and_ben();
    let photo = photo(400, 200);
    assert!(holds(&photo, SECRET));
    ben.attach("photo.jpg", &photo);
    ben.wait_for("send-picture");
    assert!(pictures(&ben).is_empty(), "nothing is sent without asking");
    ben.press("send-picture");
    ben.wait_for("picture");
    ana.wait_for("picture");
    let arrived = pictures(&ana);
    assert_eq!(arrived.len(), 1);
    assert_eq!(arrived, pictures(&ben));
    assert!(!holds(&arrived[0], SECRET), "Ana learns the place");
    ana.press("picture");
    ana.wait_for("large-picture");
    ana.press("back");
    assert_eq!(ana.runtime.state.panel, Panel::Chat);
}

#[test]
fn a_file_that_is_no_picture_is_explained_and_not_sent() {
    let (_ana, mut ben) = ana_and_ben();
    ben.attach("notes.txt", b"my notes");
    ben.wait_for("picture-trouble");
    assert!(ben.runtime.find("send-picture").is_none());
    ben.press("keep-picture");
    assert_eq!(ben.runtime.state.panel, Panel::Chat);
    assert_eq!(pictures(&ben), Vec::<Vec<u8>>::new());
}

/// Choosing a file takes a while, and meanwhile someone can open another chat.
#[test]
fn a_picture_never_ends_up_in_another_chat() {
    let relay = start_relay();
    let [mut ana, mut ben, mut eve] = ["Ana", "Ben", "Eve"].map(|name| App::start(name, &relay));
    become_contacts((&mut ana, "Ana"), (&mut ben, "Ben"));
    become_contacts((&mut ana, "Ana"), (&mut eve, "Eve"));
    ana.choose("Ben");
    ana.attach("photo.jpg", &photo(64, 32));
    ana.wait_for("send-picture");
    ana.choose("Eve");
    assert!(ana.runtime.find("send-picture").is_none(), "{}", ana.seen());
    let ben = ana
        .runtime
        .state
        .chats
        .iter()
        .find(|chat| chat.name == "Ben");
    let ben = ben.expect("they are in the list").with;
    ana.runtime.update(|screen, _| {
        screen.panel = Panel::Chat;
        screen.prepare(ben, std::path::Path::new("photo.jpg"));
    });
    assert_eq!(ana.runtime.state.panel, Panel::Chat, "Eve's chat is open");
}

/// Chooses a file as our picture, as after the dialog of the system.
fn choose_face(app: &mut App, name: &str, content: &[u8]) {
    let file = app.folder.0.join(name);
    std::fs::write(&file, content).expect("the folder of this app exists");
    app.runtime
        .update(|screen, _| screen.choose_own_face(&file));
    app.draw();
}

fn shows_own_picture(screen: &Runtime<Screen>) -> bool {
    let labels = screen
        .elements()
        .into_iter()
        .filter_map(|element| element.label);
    labels.into_iter().any(|label| label == tr!("face.label"))
}

#[test]
fn a_file_that_cannot_be_our_picture_is_explained_until_a_photo_is_chosen() {
    let mut ana = App::start("Ana", &start_relay());
    ana.runtime.update(|screen, _| screen.panel = Panel::Me);
    choose_face(&mut ana, "notes.txt", b"my notes");
    ana.wait_for("face-trouble");
    assert!(!shows_own_picture(&ana.runtime), "the letter stays");
    choose_face(&mut ana, "photo.jpg", &photo(64, 32));
    ana.wait_to_see("our picture", shows_own_picture);
    assert!(ana.runtime.find("face-trouble").is_none(), "{}", ana.seen());
}
