// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Moving to another relay (ADR-0073): contacts learn it in the chat, and nothing is lost on the way.

use crate::devices::{ALL, World, once};
use crate::people::*;
use crate::plain;
use alkanet_envelope_core::{Address, Body, Envelope};
use alkanet_messaging_core::CommandError;

fn move_to(someone: &mut Someone, relay: &str) -> Result<(), CommandError> {
    someone.act(|client, moment| client.move_relay(relay, moment))
}

/// The hellos among what was sent, with the relay and mailbox that they name.
fn hellos(sent: &[Envelope]) -> Vec<(String, String, Address)> {
    let hellos = sent.iter().map(body).filter_map(|body| match body {
        Body::Hello {
            name,
            relay,
            reply_to,
            ..
        } => Some((name, relay, reply_to)),
        _ => None,
    });
    hellos.collect()
}

fn to_ana(ben: &mut Someone, text: &str) -> Envelope {
    ben.write(ANA, text).expect("Ana is known");
    let mut sent = ben.exchange(Vec::new());
    assert_eq!(sent.len(), 1, "one message");
    sent.remove(0)
}

#[test]
fn a_move_refuses_a_relay_without_key_or_route_and_the_same_relay() {
    let (mut ana, _) = ana_and_ben();
    assert_eq!(
        move_to(&mut ana, "relay.example:443"),
        Err(CommandError::BadRelay)
    );
    // A damaged onion address leads nowhere, in either mode (ADR-0073, risk 4).
    let damaged = plain::relay("not-a-service.onion:80");
    assert_eq!(move_to(&mut ana, &damaged), Err(CommandError::BadRelay));
    assert_eq!(
        move_to(&mut ana, &plain::relay("relay")),
        Err(CommandError::NotPossible)
    );
    assert_eq!(ana.client.moves(), None);
}

/// The new mailbox from the one hello that tells Ben about the move, with no name that Ben was not told.
fn the_one_move_hello(ana: &Someone, sent: &[Envelope], new: &str) -> Address {
    let told = hellos(sent);
    assert_eq!(
        told.len(),
        1,
        "ADR-0073: one hello tells Ben about the new mailbox"
    );
    let (name, relay, address) = &told[0];
    assert_eq!(relay, new);
    let ours = &ana.client.profile().name;
    assert_ne!(name, ours, "ADR-0036: never a name Ben was not told");
    assert_eq!(name, "", "Ana told Ben no name");
    *address
}

#[test]
fn a_contact_learns_the_new_relay_and_no_message_is_lost() {
    let (mut ana, mut ben) = ana_and_ben();
    let before = to_ana(&mut ben, "before the move");
    let new = plain::relay("relay two");
    move_to(&mut ana, &new).unwrap();
    assert_eq!(ana.client.profile().relay, new);
    assert_eq!(ana.client.moves().map(|it| it.waiting), Some(vec![BEN]));
    // Sent to the old mailbox while moving, it still arrives there.
    let sent = ana.exchange(vec![before]);
    assert_eq!(ana.texts(BEN), ["before the move"]);
    let told = the_one_move_hello(&ana, &sent, &new);
    ben.exchange(sent);
    let after = to_ana(&mut ben, "after the move");
    assert_eq!(after.to, told, "ADR-0073: Ben writes to the new mailbox");
    ana.exchange(vec![after]);
    assert_eq!(ana.texts(BEN), ["before the move", "after the move"]);
    assert_eq!(
        ana.client.moves(),
        None,
        "ADR-0073: the old mailbox is dropped once it is empty"
    );
    assert_eq!(ana.relays(), vec![String::from("relay two")]);
}

#[test]
fn an_older_move_never_wins_over_a_newer_one() {
    let (mut ana, mut ben) = ana_and_ben();
    let hello = |relay: &str| Body::Hello {
        name: String::new(),
        relay: plain::relay(relay),
        reply_to: Address([8; 32]),
        account: Vec::new(),
    };
    let first = from_ana(&mut ana, hello("relay b"));
    let second = from_ana(&mut ana, hello("relay c"));
    // Ben's relay held the first move back, and delivers it late.
    ben.exchange(vec![second]);
    ben.exchange(vec![first]);
    ben.write(ANA, "hello").unwrap();
    let relays = ben.relays();
    assert!(
        relays.iter().any(|it| it.starts_with("relay c")),
        "ADR-0073: {relays:?}"
    );
    assert!(
        !relays.iter().any(|it| it.starts_with("relay b")),
        "ADR-0073: {relays:?}"
    );
}

#[test]
fn a_restart_during_a_move_keeps_every_mailbox() {
    let (mut ana, mut ben) = ana_and_ben();
    let before = to_ana(&mut ben, "before the move");
    move_to(&mut ana, &plain::relay("relay two")).unwrap();
    let mut relays = ana.relays();
    ana.restart(|_| {});
    let mut again = ana.relays();
    relays.sort();
    again.sort();
    assert_eq!(
        relays, again,
        "ADR-0073: the same mailboxes after a restart"
    );
    assert_eq!(ana.client.moves().map(|it| it.waiting), Some(vec![BEN]));
    let sent = ana.exchange(vec![before]);
    assert_eq!(ana.texts(BEN), ["before the move"]);
    ben.exchange(sent);
    let after = to_ana(&mut ben, "after the move");
    ana.restart(|_| {});
    ana.exchange(vec![after]);
    assert_eq!(ana.texts(BEN), ["before the move", "after the move"]);
    assert_eq!(ana.client.moves(), None);
}

#[test]
fn a_move_during_a_move_keeps_both_old_mailboxes_until_they_are_empty() {
    let (mut ana, mut ben) = ana_and_ben();
    let at_a = to_ana(&mut ben, "to a");
    move_to(&mut ana, &plain::relay("relay b")).unwrap();
    let sent = ana.exchange(Vec::new());
    ben.exchange(sent);
    let at_b = to_ana(&mut ben, "to b");
    move_to(&mut ana, &plain::relay("relay c")).unwrap();
    assert_eq!(ana.client.moves().map(|it| it.waiting), Some(vec![BEN]));
    let sent = ana.exchange(Vec::new());
    ben.exchange(sent);
    let at_c = to_ana(&mut ben, "to c");
    ana.exchange(vec![at_c, at_b, at_a]);
    assert_eq!(ana.texts(BEN).len(), 3, "ADR-0073: {:?}", ana.texts(BEN));
    assert_eq!(ana.client.moves(), None);
    assert_eq!(ana.relays(), vec![String::from("relay c")]);
}

#[test]
fn whoever_uses_an_invite_after_a_move_learns_the_new_relay() {
    let (mut ana, mut ben) = (Someone::new(ANA), Someone::new(BEN));
    let invite = ana.invite();
    let new = plain::relay("relay two");
    move_to(&mut ana, &new).unwrap();
    assert_eq!(invite.relay, plain::relay("relay"));
    ben.accept(&invite).unwrap();
    let hello = ben.exchange(Vec::new());
    assert_eq!(ana.exchange(hello), [], "nobody agreed yet");
    ana.allow(BEN).unwrap();
    let sent = ana.exchange(Vec::new());
    let told = hellos(&sent);
    assert!(
        told.iter().any(|(_, relay, _)| *relay == new),
        "ADR-0073: {told:?}"
    );
    ben.exchange(sent);
    let after = to_ana(&mut ben, "after the move");
    assert!(told.iter().any(|(_, _, address)| *address == after.to));
    ana.exchange(vec![after]);
    assert_eq!(ana.texts(BEN), ["after the move"]);
}

#[test]
fn every_device_of_a_contact_and_our_own_follow_a_move() {
    let mut world = World::new();
    let new = plain::relay("relay two");
    move_to(&mut world.ana, &new).unwrap();
    world.travel(8, once);
    world.write_from_every_device();
    world.travel(12, once);
    let all = ALL.to_vec();
    assert_eq!(world.chats(), [all.clone(), all.clone(), all.clone(), all]);
    assert_eq!(
        world.ana.client.moves(),
        None,
        "ADR-0073: every device moved"
    );
    let relays = world.ana.relays();
    assert!(
        relays.iter().all(|it| it == "relay two"),
        "ADR-0073: {relays:?}"
    );
}

/// Looking into an old relay without an onion address directly would show it our IP address. In private mode,
/// what waits there keeps waiting, and the contact counts as not moved (ADR-0073, security rule 1).
#[test]
fn an_old_direct_relay_is_not_looked_into_in_private_mode() {
    use alkanet_routes_core::Mode::{Fast, Private};
    let (mut ana, _) = ana_and_ben();
    ana.act(|client, _| client.set_mode(BEN, Private)).unwrap();
    let onion = format!("{}.onion:80", "a".repeat(56));
    move_to(&mut ana, &plain::relay(&onion)).unwrap();
    ana.now += 600_000;
    let requests = ana.act(|client, moment| client.due(moment, &[Fast, Private]));
    let relays: Vec<&str> = requests.iter().map(|it| it.relay.as_str()).collect();
    assert!(!relays.contains(&"relay"), "ADR-0073: {relays:?}");
    assert!(
        relays.contains(&onion.as_str()),
        "the new relay is used: {relays:?}"
    );
    assert_eq!(ana.client.moves().map(|it| it.waiting), Some(vec![BEN]));
}
