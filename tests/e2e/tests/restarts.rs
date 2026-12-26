// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Apps that crash, restart and forget, in a simulated world.

use alkanet_messaging_core::Client;
use alkanet_messaging_core::State::{Delivered, Waiting};
use alkanet_routes_core::Mode::{Fast, Private};
use e2e_tests::world::World;
use std::time::Duration;
use test_support::network::{Conditions, Node};
use test_support::seeds::for_each_seed;

fn ana_and_ben(seed: u64, conditions: Conditions) -> (World, Node, Node) {
    let mut world = World::new(seed, conditions);
    let relay = world.add_relay();
    let (ana, ben) = (
        world.add_person("Ana", relay),
        world.add_person("Ben", relay),
    );
    world.introduce(ana, ben);
    (world, ana, ben)
}

#[test]
fn messages_survive_crashes_at_any_point() {
    for_each_seed(20, |seed| {
        let mut world = World::new(seed, Conditions::POOR);
        let relay = world.add_relay();
        let (ana, ben) = (
            world.add_person("Ana", relay),
            world.add_person("Ben", relay),
        );
        world.set_crashes(30);
        world.introduce(ana, ben);
        let texts = ["one", "two", "three", "four"];
        for text in texts {
            world.write(ana, ben, text);
            world.write(ben, ana, text);
        }
        world.run_until("all messages are confirmed", |world| {
            [world.states(ana, ben), world.states(ben, ana)].concat() == [Delivered; 8]
        });
        world.run_for(Duration::from_secs(600));
        assert_eq!(world.received(ben, ana), texts);
        assert_eq!(world.received(ana, ben), texts);
    });
}

#[test]
fn a_waiting_message_keeps_its_protection_after_a_restart() {
    let (mut world, ana, ben) = ana_and_ben(1, Conditions::PERFECT);
    let (now, ben_id) = (world.now(), world.person(ben).me());
    let strict = world
        .person(ana)
        .act(now, |client, _| client.set_mode(ben_id, Private));
    assert_eq!(strict, Ok(()));
    world.write(ana, ben, "only over Tor");
    world.person(ana).crash();
    world.run_for(Duration::from_secs(600));
    assert_eq!(world.states(ana, ben), [Waiting]);
    world.set_routes(ana, &[Fast, Private]);
    world.run_until("Ben has it", |world| {
        world.received(ben, ana) == ["only over Tor"]
    });
}

#[test]
fn an_invite_works_after_a_restart() {
    let mut world = World::new(1, Conditions::PERFECT);
    let relay = world.add_relay();
    let (ana, ben) = (
        world.add_person("Ana", relay),
        world.add_person("Ben", relay),
    );
    let now = world.now();
    let invite = world.person(ana).act(now, Client::invite).unwrap();
    world.person(ana).crash();
    let accepted = world
        .person(ben)
        .act(now, |client, moment| client.accept(&invite, "Ana", moment));
    accepted.unwrap();
    world.write(ben, ana, "found you");
    world.run_until("Ana has it", |world| {
        let ben_id = world.person(ben).me();
        let known = world.person(ana).client.contacts().contains_key(&ben_id);
        known && world.received(ana, ben) == ["found you"]
    });
}

#[test]
fn a_forgotten_chat_stays_gone_and_can_start_again() {
    let (mut world, ana, ben) = ana_and_ben(1, Conditions::PERFECT);
    world.write(ben, ana, "secret");
    world.run_until("Ana has it", |world| world.received(ana, ben) == ["secret"]);
    let (now, ana_id, ben_id) = (world.now(), world.person(ana).me(), world.person(ben).me());
    let forgotten = world
        .person(ana)
        .act(now, |client, _| client.forget(ben_id));
    assert_eq!(forgotten, Ok(()));
    world.write(ben, ana, "are you there?");
    world.person(ana).crash();
    world.run_for(Duration::from_secs(600));
    assert!(world.person(ana).client.contacts().is_empty());

    let forgotten = world
        .person(ben)
        .act(now, |client, _| client.forget(ana_id));
    assert_eq!(forgotten, Ok(()));
    world.introduce(ana, ben);
    world.write(ben, ana, "hello again");
    world.run_until("Ana has only the new message", |world| {
        world.received(ana, ben) == ["hello again"]
    });
}
