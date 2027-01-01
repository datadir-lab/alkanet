// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Skipping steps in which nobody has anything due changes nothing but the speed.

use alkanet_routes_core::Mode::Fast;
use e2e_tests::world::{Look, World};
use std::time::Duration;
use test_support::network::{Conditions, Node};

const HOUR: Duration = Duration::from_secs(3_600);

/// Everything that relays and someone on the way see, and when. The encryption has randomness of its own, so the
/// same world sends other bytes each time: only their lengths can be compared.
struct Trace {
    looks: Vec<Look>,
    wire: Vec<usize>,
    read_by_relays: Vec<usize>,
    events: Vec<String>,
    end: u64,
}

fn traced(jumps: bool, conditions: Conditions, story: fn(&mut World, Node, Node)) -> Trace {
    let mut world = World::new(3, conditions);
    world.set_jumps(jumps);
    let relays = (world.add_relay(), world.add_relay());
    let ana = world.add_person("Ana", relays.0);
    let ben = world.add_person("Ben", relays.1);
    world.introduce(ana, ben);
    story(&mut world, ana, ben);
    Trace {
        looks: world.looks.clone(),
        wire: world.wire.iter().map(Vec::len).collect(),
        read_by_relays: world.read_by_relays.iter().map(Vec::len).collect(),
        events: world.events().to_vec(),
        end: world.now(),
    }
}

/// Compares the readable parts first, so that a failure shows where they differ.
fn assert_same(with: &Trace, without: &Trace) {
    assert_eq!(with.events, without.events, "jumps changed the deliveries");
    assert_eq!(with.looks, without.looks, "jumps changed the looks");
    assert_eq!(with.end, without.end, "jumps changed the end");
    assert_eq!(with.wire, without.wire, "jumps changed the wire");
    assert_eq!(
        with.read_by_relays, without.read_by_relays,
        "jumps changed the requests"
    );
}

/// Ben is offline for a day, then Ana.
fn offline_day(world: &mut World, ana: Node, ben: Node) {
    world.set_routes(ben, &[]);
    world.write(ana, ben, "are you there?");
    world.run_for(HOUR * 24);
    world.set_routes(ana, &[]);
    world.set_routes(ben, &[Fast]);
    world.run_until("Ben has it", |world| {
        world.received(ben, ana) == ["are you there?"]
    });
}

/// Both write on a network that loses, repeats and reorders, and wait an hour after.
fn poor_network(world: &mut World, ana: Node, ben: Node) {
    for text in ["one", "two", "three"] {
        world.write(ana, ben, text);
        world.write(ben, ana, text);
    }
    world.run_until("all messages arrive", |world| {
        world.received(ben, ana).len() == 3 && world.received(ana, ben).len() == 3
    });
    world.run_for(HOUR);
}

#[test]
fn a_day_offline_looks_the_same_with_and_without_jumps() {
    let story = offline_day;
    let with = traced(true, Conditions::PERFECT, story);
    let without = traced(false, Conditions::PERFECT, story);
    assert!(with.looks.len() > 1_000, "Ana looked all day");
    assert_same(&with, &without);
}

#[test]
fn a_poor_network_looks_the_same_with_and_without_jumps() {
    let story = poor_network;
    let with = traced(true, Conditions::POOR, story);
    let without = traced(false, Conditions::POOR, story);
    assert_ne!(with.events, Vec::<String>::new());
    assert_same(&with, &without);
}
