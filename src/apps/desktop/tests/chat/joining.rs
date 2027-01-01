// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A new account that starts from an invite, at the relay of whoever made it. See ADR-0067.

use crate::app::{App, Folder, PASSPHRASE, nowhere, start_relay};
use crate::meeting::make_invite;
use crate::public::open_address;
use alkanet_identity_core::Invite;
use alkanet_messaging_core::Standing;
use alkanet_messaging_ui::Input;

/// Fills the first screen as someone who got an invite, and presses start.
fn join(app: &mut App, name: &str, invite: &str, inviter: &str) {
    app.fill("name", name);
    app.fill("invite-field", invite);
    app.fill("contact-name", inviter);
    app.fill("passphrase", PASSPHRASE);
    app.fill("repeated", PASSPHRASE);
    app.press("start");
}

fn note(app: &App) -> String {
    let elements = app.runtime.elements();
    let note = elements
        .into_iter()
        .find(|element| element.key.as_deref() == Some("relay-note"));
    note.and_then(|note| note.text).unwrap_or_default()
}

#[test]
fn a_newcomer_starts_from_an_invite_without_a_relay() {
    let relay = start_relay();
    let mut ana = App::start("Ana", &relay);
    let invite = make_invite(&mut ana, "Ben");

    let mut ben = App::open(Folder::new());
    ben.draw();
    assert!(
        ben.runtime.find("relay").is_none(),
        "nobody asks for a relay"
    );
    assert!(ben.runtime.find("invite-field").is_some());
    ben.fill("contact-name", "Ana");
    let said = note(&ben);
    assert!(said.contains("relay that Ana uses"), "{said}");
    assert!(
        said.contains("IP address") && said.contains("cannot read"),
        "{said}"
    );
    ben.runtime
        .update(|screen, _| screen.contact_name = rune::TextEdit::default());
    join(&mut ben, "Ben", &invite, "Ana");
    assert!(ben.runtime.state.is_connected(), "{}", ben.problem());
    assert_eq!(
        ben.runtime.state.chats[0].name, "Ana",
        "the request is sent"
    );

    // The only relay is Ana's, so Ana can only hear from Ben through it.
    ana.wait("Ben asks", |screen| !screen.chats.is_empty());
    ana.choose("Ben");
    ana.press("allow");
    ben.choose("Ana");
    ben.wait("they know each other", |screen| {
        screen
            .open_chat()
            .is_some_and(|chat| chat.standing == Standing::Confirmed)
    });
    ben.fill("draft", "Thanks for the invite");
    ben.press("send");
    ana.wait("Ben's message", |screen| {
        !screen.chats[0].messages.is_empty()
    });
    assert_eq!(ana.texts(), ["Thanks for the invite"]);
}

#[test]
fn a_damaged_or_expired_invite_creates_no_account() {
    let mut ana = App::start("Ana", &nowhere());
    let invite = make_invite(&mut ana, "Ben");
    let mut expired = Invite::from_text(&invite).expect("Ana made it");
    expired.expires_at = 1;
    for (pasted, problem) in [
        ("alkanet:abc".to_owned(), "not a complete invite"),
        (
            "alkanet-public:abc".to_owned(),
            "not a complete public address",
        ),
        (expired.to_text(), "too old"),
    ] {
        let mut ben = App::open(Folder::new());
        join(&mut ben, "Ben", &pasted, "Ana");
        let screen = &ben.runtime.state;
        assert!(!screen.is_connected());
        let said = screen.problem_of(Input::Invite).unwrap_or_default();
        assert!(said.contains(problem), "{pasted}: {said}");
        assert!(ben.runtime.find("problem-invite-field").is_some());
        assert!(
            !alkanet_messaging_disk::exists(&ben.folder.0),
            "{pasted}: an account was saved"
        );
    }
}

#[test]
fn a_public_address_works_like_an_invite() {
    let relay = start_relay();
    let mut ana = App::start("Ana", &relay);
    let address = open_address(&mut ana, "The newspaper");
    let mut ben = App::open(Folder::new());
    join(&mut ben, "Ben", &address, "Newspaper");
    assert!(ben.runtime.state.is_connected(), "{}", ben.problem());
    ben.wait("the address is found", |screen| !screen.chats.is_empty());
    assert_eq!(ben.runtime.state.chats[0].name, "Newspaper");
}

#[test]
fn people_who_know_a_relay_still_type_it() {
    let mut app = App::open(Folder::new());
    app.press("with-relay");
    assert!(app.runtime.find("relay").is_some());
    assert!(app.runtime.find("invite-field").is_none());
    assert!(app.runtime.find("relay-note").is_none());
    app.press("join");
    assert!(app.runtime.find("relay").is_none());
}

#[test]
fn the_invite_form_fits_a_small_phone() {
    let window = (360.0, 640.0);
    let mut app = App::open_with(Folder::new(), window);
    app.press("start");
    for key in [
        "join",
        "with-relay",
        "name",
        "invite-field",
        "relay-note",
        "contact-name",
        "passphrase",
        "repeated",
    ] {
        let elements = app.runtime.elements();
        let found = elements
            .into_iter()
            .find(|element| element.key.as_deref() == Some(key));
        let [left, _, width, _] = found.unwrap_or_else(|| panic!("{key} is shown")).rect;
        assert!(
            left >= 16.0 && left + width <= window.0 - 16.0,
            "{key}: {left}, {width}"
        );
    }
}
