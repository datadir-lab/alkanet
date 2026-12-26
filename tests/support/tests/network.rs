// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! How the simulated network behaves.

use std::collections::BTreeSet;
use std::time::Duration;
use test_support::network::{Conditions, Delivery, Network, Node};
use test_support::seeds::for_each_seed;

const ANA: Node = Node(0);
const BO: Node = Node(1);
const CY: Node = Node(2);
const HOUR: Duration = Duration::from_secs(3_600);

fn arrivals(network: &mut Network) -> Vec<Delivery> {
    let deadline = network.now() + HOUR;
    std::iter::from_fn(|| network.next_before(deadline)).collect()
}

/// Sends 200 numbered messages and returns what arrives.
fn numbered(seed: u64, conditions: Conditions) -> Vec<Delivery> {
    let mut network = Network::new(seed, conditions);
    for number in 0..200 {
        network.send(ANA, BO, &[number]);
    }
    arrivals(&mut network)
}

fn numbers(deliveries: &[Delivery]) -> Vec<u8> {
    deliveries
        .iter()
        .map(|delivery| delivery.bytes[0])
        .collect()
}

#[test]
fn a_perfect_network_delivers_once_and_in_order() {
    let deliveries = numbered(0, Conditions::PERFECT);
    assert_eq!(numbers(&deliveries), (0..200).collect::<Vec<u8>>());
    let last = &deliveries[199];
    assert_eq!((last.from, last.to), (ANA, BO));
    assert_eq!(last.at, Duration::from_millis(10));
}

#[test]
fn the_same_seed_gives_the_same_run() {
    for_each_seed(20, |seed| {
        assert_eq!(
            numbered(seed, Conditions::POOR),
            numbered(seed, Conditions::POOR)
        );
    });
    assert_ne!(numbered(1, Conditions::POOR), numbered(2, Conditions::POOR));
}

#[test]
fn a_poor_network_loses_repeats_and_reorders() {
    let deliveries = numbered(0, Conditions::POOR);
    let found = numbers(&deliveries);
    let distinct: BTreeSet<u8> = found.iter().copied().collect();
    assert!((120..190).contains(&distinct.len()), "{}", distinct.len());
    assert!(found.len() > distinct.len(), "nothing was repeated");
    assert!(!found.is_sorted(), "nothing was reordered");
    let limits = Conditions::POOR.shortest_delay..=Conditions::POOR.longest_delay;
    assert!(
        deliveries
            .iter()
            .all(|delivery| limits.contains(&delivery.at))
    );
}

#[test]
fn a_split_separates_groups_until_it_heals() {
    let mut network = Network::new(0, Conditions::PERFECT);
    network.split(&[&[ANA, BO]]);
    network.send(ANA, BO, &[1]);
    network.send(ANA, CY, &[2]);
    network.send(CY, Node(3), &[3]);
    assert_eq!(numbers(&arrivals(&mut network)), [1, 3]);
    network.heal();
    network.send(ANA, CY, &[4]);
    assert_eq!(numbers(&arrivals(&mut network)), [4]);
}

#[test]
fn a_split_also_stops_messages_on_their_way() {
    let mut network = Network::new(0, Conditions::PERFECT);
    network.send(ANA, BO, &[1]);
    network.split(&[&[ANA]]);
    assert_eq!(arrivals(&mut network), []);
}

#[test]
fn a_message_sent_during_a_split_stays_lost() {
    let mut network = Network::new(0, Conditions::PERFECT);
    network.split(&[&[ANA]]);
    network.send(ANA, BO, &[1]);
    network.heal();
    assert_eq!(arrivals(&mut network), []);
}

#[test]
fn the_clock_stops_at_the_deadline() {
    let mut network = Network::new(0, Conditions::PERFECT);
    network.send(ANA, BO, &[1]);
    let early = Duration::from_millis(9);
    assert_eq!(network.next_before(early), None);
    assert_eq!(network.now(), early);
    assert!(network.next_before(HOUR).is_some());
    assert_eq!(network.now(), Duration::from_millis(10));
    assert_eq!(network.next_before(Duration::ZERO), None);
    assert_eq!(
        network.now(),
        Duration::from_millis(10),
        "time never runs backwards"
    );
}

#[test]
#[should_panic(expected = "shortest delay")]
fn impossible_delays_are_rejected() {
    let longest_delay = Duration::ZERO;
    let _ = Network::new(
        0,
        Conditions {
            longest_delay,
            ..Conditions::PERFECT
        },
    );
}

/// Ana repeats a message every second until Bo confirms it, although the network is split at first.
#[test]
fn repeating_until_confirmed_survives_a_split() {
    for_each_seed(100, |seed| {
        let mut network = Network::new(seed, Conditions::POOR);
        network.split(&[&[ANA], &[BO]]);
        for second in 1..=300 {
            if second == 30 {
                network.heal();
            }
            network.send(ANA, BO, b"hello");
            while let Some(delivery) = network.next_before(Duration::from_secs(second)) {
                if delivery.to == ANA {
                    assert!(second >= 30, "a message crossed the split");
                    return;
                }
                network.send(BO, ANA, b"confirmed");
            }
        }
        panic!("never confirmed");
    });
}
