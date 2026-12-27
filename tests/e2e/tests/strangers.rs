// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What people and relays learn before and after someone becomes a contact, with real encryption. See ADR-0030.

use alkanet_crypto_core::Identity;
use alkanet_identity_core::Invite;
use alkanet_messaging_core::Standing;
use alkanet_messaging_core::State::{Delivered, Sent};
use alkanet_relays_core::Request;
use e2e_tests::online::NAMES;
use e2e_tests::world::World;
use std::collections::BTreeSet;
use std::time::Duration;
use test_support::network::{Conditions, Node};

const DAY: Duration = Duration::from_hours(24);
/// Shorter pieces are equal by chance, or lengths and versions.
const PIECE: usize = 8;

fn invite(world: &mut World, host: Node, name: &str) -> Invite {
    let now = world.now();
    let invite = world
        .person(host)
        .act(now, |client, moment| client.invite(name, moment));
    invite.expect("keys are made")
}

fn pieces(bytes: &[u8]) -> BTreeSet<Vec<u8>> {
    bytes.windows(PIECE).map(<[u8]>::to_vec).collect()
}

/// Two people, or two groups, put together what they know, to find out whether they talk to the same person.
/// The account, the relay and the key of the device give it away. Anything else would be a mistake.
#[test]
fn two_invites_have_only_the_account_the_relay_and_the_device_in_common() {
    let mut world = World::new(1, Conditions::PERFECT);
    let relay = world.add_relay();
    let ana = world.add_person("Ana", relay);
    let (one, two) = (
        invite(&mut world, ana, "Ben"),
        invite(&mut world, ana, "Eve"),
    );
    assert_eq!((&one.account, &one.relay), (&two.account, &two.relay));
    assert_ne!(one.address, two.address);
    let Identity(device) = world.person(ana).me();
    let without_device = |keys: &[u8]| {
        let mut places = 0..keys.len();
        let place = places.find(|place| keys[*place..].starts_with(&device));
        let place = place.expect("sessions need the key of the device");
        let (before, after) = (&keys[..place], &keys[place + device.len()..]);
        &pieces(before) | &pieces(after)
    };
    let (one, two) = (without_device(&one.keys), without_device(&two.keys));
    let common: Vec<_> = one.intersection(&two).collect();
    assert!(common.is_empty(), "{common:?}");
}

/// Ben's message waits at the relay. Neither he nor the relay sees any reaction before Ana agrees.
#[test]
fn nothing_comes_back_before_we_agree_and_nothing_is_lost() {
    let mut world = World::new(1, Conditions::PERFECT);
    let relay = world.add_relay();
    let (ana, ben) = (
        world.add_person("Ana", relay),
        world.add_person("Ben", relay),
    );
    let used = invite(&mut world, ana, "Ben");
    let now = world.now();
    let accepted = world
        .person(ben)
        .act(now, |client, moment| client.accept(&used, NAMES, moment));
    let ana_id = accepted.expect("it is new");
    world.write(ben, ana, "it is me");
    let ben_id = world.person(ben).me();
    world.run_until("Ana is asked", |world| {
        world.standing(ana, ben_id) == Some(Standing::Requested)
    });
    world.run_for(Duration::from_secs(60));
    world.read_by_relays.clear();
    world.person(ana).crash();
    world.run_for(DAY / 4);
    let requests = world.read_by_relays.iter();
    let requests: Vec<_> = requests
        .filter_map(|one| Request::decode(one).ok())
        .collect();
    assert!(!requests.is_empty(), "Ben looks for an answer");
    for request in requests {
        let visited = match request {
            Request::Open { address, .. } | Request::Next { address, .. } => address,
            Request::Drop { .. } => panic!("somebody was told something"),
        };
        assert_ne!(visited, used.address, "Ana's app was there");
    }
    assert_eq!(world.standing(ben, ana_id), Some(Standing::Unconfirmed));
    assert_eq!(
        world.states(ben, ana),
        [Sent],
        "it is not marked as delivered"
    );
    assert!(
        world.chat(ana, ben).is_empty(),
        "and Ana's app has not fetched it"
    );

    world.allow(ana, ben);
    world.run_until("Ben knows", |world| world.states(ben, ana) == [Delivered]);
    assert_eq!(world.received(ana, ben), ["it is me"]);
    assert_eq!(world.standing(ben, ana_id), Some(Standing::Confirmed));
}

/// Somebody forwarded the invite. Only the first one is asked about, and the other one gets nowhere.
#[test]
fn two_people_cannot_both_use_an_invite() {
    let mut world = World::new(3, Conditions::POOR);
    let relay = world.add_relay();
    let people = ["Ana", "Ben", "Eve"].map(|name| world.add_person(name, relay));
    let [ana, ben, eve] = people;
    let used = invite(&mut world, ana, "Ben");
    let now = world.now();
    for person in [ben, eve] {
        let accepted = world
            .person(person)
            .act(now, |client, moment| client.accept(&used, NAMES, moment));
        accepted.expect("it is new for them");
        world.write(person, ana, "it is me, Ben");
    }
    let ids = [ben, eve].map(|person| world.person(person).me());
    world.run_until("Ana is asked", |world| {
        ids.iter().any(|id| world.standing(ana, *id).is_some())
    });
    let first = usize::from(world.standing(ana, ids[0]).is_none());
    let (first, second) = ([ben, eve][first], [ben, eve][1 - first]);
    world.allow(ana, first);
    world.run_until("the first one knows", |world| {
        world.states(first, ana) == [Delivered]
    });
    world.run_for(Duration::from_secs(3_600));
    let late = world.person(second).me();
    assert_eq!(world.standing(ana, late), None);
    assert_eq!(world.states(second, ana), [Sent]);
    assert_eq!(world.received(ana, first), ["it is me, Ben"]);
}
