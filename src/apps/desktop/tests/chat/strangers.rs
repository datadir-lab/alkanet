// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What people see when someone uses their invite. See ADR-0030.

use crate::app::{App, start_relay};
use alkanet_messaging_core::{Doubt, Standing, State};
use alkanet_messaging_ui::{Panel, Screen};

fn invite_for(ana: &mut App, name: &str) -> String {
    ana.press("new-chat");
    ana.press("invite");
    ana.fill("guest-name", name);
    ana.press("make-invite");
    let Panel::NewInvite(invite) = ana.runtime.state.panel.clone() else {
        panic!("the invite is shown: {}", ana.seen());
    };
    ana.press("done");
    invite
}

/// Uses an invite, and tells this name.
fn use_invite(guest: &mut App, invite: &str, ours: &str) {
    guest.press("new-chat");
    guest.press("use-invite");
    guest.fill("contact-name", "Ana");
    guest.fill("invite-field", invite);
    guest.replace("own-name", ours, |screen| &mut screen.own_name);
    guest.press("add");
}

fn open_standing(screen: &Screen) -> Option<Standing> {
    screen.open_chat().map(|chat| chat.standing)
}

#[test]
fn a_strangers_own_name_is_hidden_until_we_want_to_see_it() {
    let relay = start_relay();
    let (mut ana, mut eve) = (App::start("Ana", &relay), App::start("Eve", &relay));
    let invite = invite_for(&mut ana, "Ben");
    use_invite(&mut eve, &invite, "something hateful");
    ana.wait("someone used the invite", |screen| {
        open_standing(screen) == Some(Standing::Requested)
    });
    assert_eq!(ana.runtime.state.chats[0].name, "Ben");
    assert!(ana.runtime.find("claimed").is_none(), "it is not shown");
    assert!(
        ana.runtime.find("draft").is_none(),
        "there is nothing to write"
    );
    ana.press("reveal");
    assert!(ana.runtime.find("claimed").is_some());

    ana.press("decline");
    assert_eq!(ana.runtime.state.chats, []);
    eve.fill("draft", "hello?");
    eve.press("send");
    eve.wait("it is at the relay", |screen| {
        screen.chats[0].messages[0].state == State::Sent
    });
    let standing = open_standing(&eve.runtime.state);
    assert_eq!(standing, Some(Standing::Unconfirmed), "Eve is not told");
}

#[test]
fn a_copied_name_is_pointed_out_before_and_after_we_agree() {
    let relay = start_relay();
    let mut ana = App::start("Ana", &relay);
    let (mut ben, mut eve) = (App::start("Ben", &relay), App::start("Eve", &relay));
    let invite = invite_for(&mut ana, "Ben");
    use_invite(&mut ben, &invite, "Ben");
    ana.wait("Ben used it", |screen| screen.open_chat().is_some());
    assert!(ana.runtime.find("doubt").is_none(), "Ben may be called Ben");
    ana.press("allow");

    let invite = invite_for(&mut ana, "Eve");
    use_invite(&mut eve, &invite, "B\u{435}n");
    ana.wait("Eve used it", |screen| screen.chats.len() == 2);
    let chats = &ana.runtime.state.chats;
    let eve = chats.iter().find(|chat| chat.name == "Eve").unwrap();
    assert_eq!(eve.doubts, [Doubt::Resembles("Ben".to_owned())]);
    let with = eve.with;
    ana.runtime.update(|screen, _| screen.open = Some(with));
    ana.draw();
    assert!(ana.runtime.find("doubt").is_some());
    ana.press("allow");
    assert_eq!(open_standing(&ana.runtime.state), Some(Standing::Confirmed));
    assert!(ana.runtime.find("doubt").is_some(), "the warning stays");
}

#[test]
fn our_name_is_filled_in_and_can_be_left_out() {
    let relay = start_relay();
    let (mut ana, mut ben) = (App::start("Ana", &relay), App::start("Benedikt", &relay));
    let invite = invite_for(&mut ana, "Ben");
    ben.press("new-chat");
    ben.press("use-invite");
    assert_eq!(ben.runtime.state.own_name.text, "Benedikt");
    ben.press("back");
    use_invite(&mut ben, &invite, "");
    ana.wait("Ben used it", |screen| screen.open_chat().is_some());
    assert_eq!(ana.runtime.state.chats[0].claimed, "");
    assert!(ana.runtime.find("reveal").is_none());
}

#[test]
fn an_unused_invite_can_be_withdrawn() {
    let relay = start_relay();
    let mut ana = App::start("Ana", &relay);
    ana.press("new-chat");
    ana.press("invite");
    ana.press("make-invite");
    assert!(ana.problem().contains("who the invite is for"));
    ana.press("back");
    invite_for(&mut ana, "Ben");
    ana.press("new-chat");
    assert_eq!(ana.runtime.state.invites[0].days, 14);
    ana.press("withdraw-0");
    assert_eq!(ana.runtime.state.invites, []);
    assert!(ana.runtime.find("withdraw-0").is_none());
}
