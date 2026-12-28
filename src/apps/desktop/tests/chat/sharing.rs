// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Sharing a place or a contact through the screen. See ADR-0048.

use crate::app::{App, ana_and_ben, become_contacts, start_relay};
use alkanet_messaging_ui::Panel;

#[test]
fn a_place_is_shared() {
    let (mut ana, mut ben) = ana_and_ben();
    ben.press("attach");
    ben.press("share-place");
    ben.press("send-place");
    assert!(ben.problem().contains("position"), "{}", ben.seen());
    ben.fill("position", "somewhere");
    ben.press("send-place");
    assert!(ben.problem().contains("two numbers"), "{}", ben.seen());
    ben.replace("position", "48.2082° N, 16.3738° E", |screen| {
        &mut screen.sharing.position
    });
    ben.fill("spot", "The old gate");
    ben.press("send-place");
    assert_eq!(ben.runtime.state.panel, Panel::Chat);
    assert!(!ben.runtime.state.sharing.is_open);
    ana.wait_for("copy-place");
    assert_eq!(ana.texts(), ["The old gate\ngeo:48.20820,16.37380"]);
    ana.press("copy-place");
}

/// What was typed for one person must not be sent to another.
#[test]
fn a_place_never_ends_up_in_another_chat() {
    let relay = start_relay();
    let [mut ana, mut ben, mut eve] = ["Ana", "Ben", "Eve"].map(|name| App::start(name, &relay));
    become_contacts((&mut ana, "Ana"), (&mut ben, "Ben"));
    become_contacts((&mut ana, "Ana"), (&mut eve, "Eve"));
    ana.open_from_list("Ben");
    ana.press("attach");
    ana.press("share-place");
    ana.fill("position", "48.2, 16.3");
    ana.open_from_list("Eve");
    assert!(ana.runtime.find("send-place").is_none(), "{}", ana.seen());
    ana.press("attach");
    ana.press("share-place");
    assert_eq!(ana.runtime.state.sharing.position.text, "");
}

#[test]
fn a_contact_is_shared_only_by_asking_both() {
    let relay = start_relay();
    let [mut ana, mut ben, mut eve] = ["Ana", "Ben", "Eve"].map(|name| App::start(name, &relay));
    become_contacts((&mut ana, "Ana"), (&mut ben, "Ben"));
    become_contacts((&mut ana, "Ana"), (&mut eve, "Eve"));
    ana.open_from_list("Ben");
    ana.press("attach");
    ana.press("share-contact");
    assert_eq!(ana.runtime.state.panel, Panel::Introduce);
    assert_eq!(ana.texts(), Vec::<String>::new(), "nothing is sent yet");
}
