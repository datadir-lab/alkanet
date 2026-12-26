// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Conversations in a simulated world.

use alkanet_messaging_core::Client;
use alkanet_messaging_core::State::{Delivered, Sent, Waiting};
use alkanet_routes_core::Mode::{Fast, Private};
use e2e_tests::world::World;
use std::time::Duration;
use test_support::network::{Conditions, Node};
use test_support::seeds::for_each_seed;

const HOUR: Duration = Duration::from_secs(3_600);

/// Ana and Ben, who know each other and use different relays.
fn ana_and_ben(seed: u64, conditions: Conditions) -> (World, Node, Node) {
    let mut world = World::new(seed, conditions);
    let relays = (world.add_relay(), world.add_relay());
    let ana = world.add_person("Ana", relays.0);
    let ben = world.add_person("Ben", relays.1);
    world.introduce(ana, ben);
    (world, ana, ben)
}

#[test]
fn a_poor_network_loses_repeats_and_reorders_nothing() {
    for_each_seed(20, |seed| {
        let (mut world, ana, ben) = ana_and_ben(seed, Conditions::POOR);
        let texts = ["one", "two", "three", "four"];
        for text in texts {
            world.write(ana, ben, text);
            world.write(ben, ana, text);
        }
        world.run_until("all messages are confirmed", |world| {
            let states = [world.states(ana, ben), world.states(ben, ana)].concat();
            states == [Delivered; 8]
        });
        assert_eq!(world.received(ben, ana), texts);
        assert_eq!(world.received(ana, ben), texts);
        world.run_for(HOUR);
        assert_eq!(
            world.received(ben, ana),
            texts,
            "nothing arrives again later"
        );
    });
}

#[test]
fn a_message_reaches_someone_who_was_offline() {
    for_each_seed(5, |seed| {
        let (mut world, ana, ben) = ana_and_ben(seed, Conditions::PERFECT);
        world.set_routes(ben, &[]);
        world.write(ana, ben, "are you there?");
        world.run_for(HOUR * 24);
        assert_eq!(world.states(ana, ben), [Sent]);
        world.set_routes(ana, &[]);
        world.set_routes(ben, &[Fast]);
        world.run_until("Ben has it", |world| {
            world.received(ben, ana) == ["are you there?"]
        });
    });
}

#[test]
fn messages_survive_a_split_network() {
    for_each_seed(5, |seed| {
        let (mut world, ana, ben) = ana_and_ben(seed, Conditions::POOR);
        world.network.split(&[&[ana], &[ben]]);
        world.write(ana, ben, "from here");
        world.write(ben, ana, "from there");
        world.run_for(HOUR);
        assert_eq!(world.states(ana, ben), [Waiting]);
        world.network.heal();
        world.run_until("both have both", |world| {
            [world.states(ana, ben), world.states(ben, ana)].concat() == [Delivered; 2]
        });
    });
}

#[test]
fn a_private_message_never_uses_a_fast_route() {
    let (mut world, ana, ben) = ana_and_ben(1, Conditions::PERFECT);
    let ben_identity = world.person(ben).me();
    let set = |world: &mut World, mode| {
        world
            .person(ana)
            .client
            .set_mode(ben_identity, mode)
            .unwrap();
    };
    set(&mut world, Private);
    world.write(ana, ben, "secret meeting");
    set(&mut world, Fast);
    world.write(ana, ben, "nice weather");
    world.run_for(HOUR);
    assert_eq!(world.states(ana, ben), [Waiting, Waiting]);
    assert_eq!(world.received(ben, ana), Vec::<String>::new());

    world.set_routes(ana, &[Fast, Private]);
    world.run_until("a private route works", |world| {
        world.received(ben, ana).len() == 2
    });
    assert_eq!(world.received(ben, ana), ["secret meeting", "nice weather"]);
}

#[test]
fn a_relay_that_forgot_everything_is_set_up_again() {
    let mut world = World::new(1, Conditions::PERFECT);
    let relay = world.add_relay();
    let (ana, ben) = (
        world.add_person("Ana", relay),
        world.add_person("Ben", relay),
    );
    world.introduce(ana, ben);
    world.restart_relay(relay);
    world.write(ana, ben, "still there?");
    world.run_until("Ben has it", |world| {
        world.received(ben, ana) == ["still there?"]
    });
}

#[test]
fn relays_never_see_who_talks_or_what_they_say() {
    let (mut world, ana, ben) = ana_and_ben(3, Conditions::PERFECT);
    world.write(ana, ben, "meet at the old mill");
    world.run_until("Ben has it", |world| world.states(ana, ben) == [Delivered]);
    let identities = [world.person(ana).me(), world.person(ben).me()];
    let mut hidden: Vec<&[u8]> = vec![b"meet at the old mill", b"old mill", b"Ana", b"Ben"];
    hidden.extend(identities.iter().map(|identity| &identity.0[1..]));
    let wire = world.wire.concat();
    assert!(wire.len() > 1_000, "something was recorded");
    for secret in hidden {
        assert!(
            !wire.windows(secret.len()).any(|part| part == secret),
            "{secret:?}"
        );
    }
}

#[test]
fn forged_envelopes_do_not_block_real_ones() {
    let (mut world, ana, ben) = ana_and_ben(4, Conditions::PERFECT);
    world.write(ana, ben, "first");
    world.run_until("Ben has it", |world| world.states(ana, ben) == [Delivered]);
    let dropped = world.wire.iter().find_map(|bytes| {
        let request = alkanet_relays_core::Request::decode(bytes).ok()?;
        let alkanet_relays_core::Request::Drop { envelope } = request else {
            return None;
        };
        alkanet_envelope_core::Envelope::decode(&envelope).ok()
    });
    let mut forged = dropped.expect("a message was dropped off");
    forged.sealed[40] ^= 1;
    let forged = alkanet_relays_core::Request::Drop {
        envelope: forged.encode().unwrap(),
    };
    let relays = [Node(1_000), Node(1_001)];
    for relay in relays {
        let framed = [&[0xFF; 8], forged.encode().as_slice()].concat();
        world.network.send(Node(0), relay, &framed);
    }
    world.write(ana, ben, "second");
    world.write(ben, ana, "third");
    world.run_until("both have both", |world| {
        world.received(ben, ana) == ["first", "second"] && world.received(ana, ben) == ["third"]
    });
    let (ana_identity, ben_identity) = (world.person(ana).me(), world.person(ben).me());
    let unreadable = world.person(ana).client.contacts()[&ben_identity].unreadable
        + world.person(ben).client.contacts()[&ana_identity].unreadable;
    assert_eq!(unreadable, 1, "and people can be told");
}

/// Eve has Ana's identity key, for example from a quantum computer, and an unused invite from Ben.
#[test]
fn a_stolen_identity_does_not_get_into_the_chat() {
    for_each_seed(5, |seed| {
        let (mut world, ana, ben) = ana_and_ben(seed, Conditions::PERFECT);
        let relay = Node(1_000);
        let eve = world.add_thief(ana, relay);
        let now = world.now();
        let invite = world.person(ben).act(now, Client::invite).unwrap();
        let accepted = world
            .person(eve)
            .act(now, |client, moment| client.accept(&invite, "Ben", moment));
        accepted.unwrap();
        world.write(eve, ben, "this is Ana");
        world.write(ana, ben, "before");
        world.run_for(HOUR);
        world.person(ben).crash();
        world.write(ben, ana, "are you well?");
        world.write(ana, ben, "after");
        world.run_until("Ana and Ben still talk", |world| {
            [world.states(ana, ben), world.states(ben, ana)].concat() == [Delivered; 3]
        });
        assert_eq!(world.received(ben, ana), ["before", "after"]);
        assert_eq!(world.received(ana, ben), ["are you well?"]);
    });
}
