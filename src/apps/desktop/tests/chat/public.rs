// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A public address through the screens, with a running relay. See ADR-0038.

use crate::app::{App, PASSPHRASE, become_contacts, start_relay};
use alkanet_messaging_core::{Doubt, Standing, Trouble};
use alkanet_messaging_ui::{Account, Chat, Panel, Screen};

pub fn open_address(app: &mut App, name: &str) -> String {
    app.press("me");
    app.press("public");
    app.replace("public-name", name, |screen| &mut screen.public_name);
    app.press("open-public");
    let public = app.runtime.state.public.clone();
    public.expect("the address is open").address
}

fn ask(app: &mut App, address: &str, ours: &str) {
    app.press("new-chat");
    app.press("use-invite");
    app.fill("invite-field", address);
    app.fill("contact-name", "Newspaper");
    app.replace("own-name", ours, |screen| &mut screen.own_name);
    app.press("add");
    assert_eq!(app.problem(), "");
}

fn from_public(screen: &Screen) -> Option<&Chat> {
    let mut chats = screen.chats.iter();
    chats.find(|chat| chat.with.account == Account::Public)
}

/// Opens the request of whoever asked at the public address.
fn open_request(app: &mut App) {
    app.wait("someone asks", |screen| from_public(screen).is_some());
    let with = from_public(&app.runtime.state).expect("they asked").with;
    app.runtime.update(|screen, _| screen.open = Some(with));
    app.runtime.update(|screen, _| screen.panel = Panel::Chat);
    app.draw();
}

#[test]
fn someone_asks_at_a_public_address_and_talks_once_accepted() {
    let relay = start_relay();
    let (mut ana, mut ben) = (App::start("Ana", &relay), App::start("Ben", &relay));
    let address = open_address(&mut ana, "The newspaper");
    ask(&mut ben, &address, "Ben");
    ben.wait("the address is found", |screen| {
        screen.open_chat().is_some()
    });
    ben.runtime.update(|screen, _| screen.panel = Panel::Chat);
    ben.draw();
    assert!(ben.runtime.find("draft").is_none(), "Ben cannot write yet");

    open_request(&mut ana);
    ana.press("allow");
    assert!(ana.problem().contains("name for this person"));
    ana.fill("contact-name", "Ben from the news");
    ana.press("allow");
    assert_eq!(ana.problem(), "");
    ben.wait("Ana accepted", |screen| {
        screen.chats[0].standing == Standing::Confirmed && !screen.chats[0].claimed.is_empty()
    });
    assert_eq!(ben.runtime.state.chats[0].claimed, "The newspaper");
    ben.fill("draft", "I have a story");
    ben.press("send");
    ana.wait("the story", |screen| {
        from_public(screen).is_some_and(|chat| chat.messages.len() == 1)
    });

    // Everything is there after closing the app, and the address too.
    let mut ana = ana.restart();
    ana.fill("passphrase", PASSPHRASE);
    ana.press("start");
    assert_eq!(ana.runtime.state.public.as_ref().unwrap().address, address);
    let chat = from_public(&ana.runtime.state).expect("Ben is still there");
    assert_eq!(chat.name, "Ben from the news");
}

#[test]
fn a_public_address_can_use_another_relay_than_private_chats() {
    let (usual, other) = (start_relay(), start_relay());
    let mut ana = App::start("Ana", &usual);
    ana.press("me");
    ana.press("public");
    assert_eq!(ana.runtime.state.relay.text, usual, "it is filled in");
    ana.replace("relay", &other, |screen| &mut screen.relay);
    ana.press("open-public");
    let address = ana.runtime.state.public.clone().unwrap().address;
    let mut ben = App::start("Ben", &usual);
    ask(&mut ben, &address, "");
    open_request(&mut ana);
}

/// Otherwise one press could tell a stranger who is behind the public address.
#[test]
fn the_public_account_shares_nothing_with_private_chats() {
    let relay = start_relay();
    let [mut ana, mut ben, mut eve] = ["Ana", "Ben", "Eve"].map(|name| App::start(name, &relay));
    become_contacts((&mut ana, "Ana"), (&mut ben, "Ben"));
    let address = open_address(&mut ana, "");
    // Eve pretends to be the private contact Ben.
    ask(&mut eve, &address, "Ben");
    open_request(&mut ana);
    let chat = ana.runtime.state.open_chat().unwrap();
    assert_eq!(chat.doubts, [Doubt::Resembles("Ben".to_owned())]);
    ana.fill("contact-name", "Reader");
    ana.press("allow");

    ana.press("about");
    assert_eq!(
        ana.runtime.state.own_name.text, "",
        "the private name stays"
    );
    ana.press("introduce");
    assert!(ana.runtime.find("introduce-0").is_none());
    assert!(ana.runtime.find("introduce-1").is_none());
    let code = |app: &mut App, name: &str| {
        app.choose(name);
        app.runtime.update(|screen, _| screen.panel = Panel::Chat);
        app.press("about");
        app.press("check");
        app.runtime.state.own_code.digits.clone()
    };
    eve.wait("Ana accepted", |screen| {
        screen
            .chats
            .first()
            .is_some_and(|chat| chat.standing == Standing::Confirmed)
    });
    ana.wait("both are contacts", |screen| {
        screen
            .chats
            .iter()
            .all(|chat| chat.standing == Standing::Confirmed)
    });
    let (private, public) = (code(&mut ana, "Ben"), code(&mut ana, "Reader"));
    assert!(!private.is_empty() && !public.is_empty());
    assert_ne!(private, public, "each account has a code of its own");
}

#[test]
fn an_address_is_replaced_and_given_up_only_after_a_question() {
    let relay = start_relay();
    let (mut ana, mut ben) = (App::start("Ana", &relay), App::start("Ben", &relay));
    let first = open_address(&mut ana, "");
    ana.press("replace-public");
    ana.press("back");
    assert_eq!(ana.runtime.state.public.as_ref().unwrap().address, first);
    ana.press("replace-public");
    ana.press("confirm-replace");
    let second = ana.runtime.state.public.clone().unwrap().address;
    assert_ne!(first, second);
    ana.press("give-up-public");
    ana.press("confirm-give-up");
    assert_eq!(ana.runtime.state.public, None);
    // Until then, the relay may still show the card, also of the first address.
    ana.wait("the relay took the address down", |screen| {
        screen.taking_down == 0
    });

    ask(&mut ben, &second, "");
    ben.wait("nobody is there", |screen| {
        screen
            .wanted
            .iter()
            .any(|one| one.trouble == Some(Trouble::Missing))
    });
    assert_eq!(ben.runtime.state.chats, []);
    ben.press("stop-0");
    assert_eq!(ben.runtime.state.wanted, []);
}

#[test]
fn a_damaged_address_is_explained() {
    let mut ben = App::start("Ben", &crate::app::nowhere());
    ben.press("new-chat");
    ben.press("use-invite");
    ben.fill("invite-field", "alkanet-public:abc");
    ben.fill("contact-name", "Newspaper");
    ben.press("add");
    assert!(ben.problem().contains("not a complete public address"));
}

/// Otherwise two people could compare messages, and find out that both accounts belong to Ana.
#[test]
fn forwarding_stays_inside_one_account() {
    let relay = start_relay();
    let [mut ana, mut ben, mut eve] = ["Ana", "Ben", "Eve"].map(|name| App::start(name, &relay));
    become_contacts((&mut ana, "Ana"), (&mut eve, "Eve"));
    let private = ana.runtime.state.chats[0].with;
    let address = open_address(&mut ana, "The newspaper");
    ask(&mut ben, &address, "Ben");
    open_request(&mut ana);
    ana.fill("contact-name", "Ben");
    ana.press("allow");
    ana.fill("draft", "thank you");
    ana.press("send");
    assert_eq!(ana.problem(), "");
    ana.press("more");
    ana.press("forward");
    assert!(ana.runtime.find("receiver-0").is_some(), "{}", ana.seen());
    assert!(ana.runtime.find("receiver-1").is_none(), "{}", ana.seen());
    // Even if the list were wrong, the app refuses.
    let Panel::Forward(message, _) = ana.runtime.state.panel.clone() else {
        panic!("it asks to whom");
    };
    let panel = Panel::Forward(message, vec![private]);
    ana.runtime.update(|screen, _| screen.panel = panel);
    ana.draw();
    ana.press("forward-now");
    assert_ne!(ana.problem(), "");
    let chats = &ana.runtime.state.chats;
    let kept = chats.iter().find(|chat| chat.with == private);
    assert_eq!(kept.expect("Eve is there").messages, []);
}
