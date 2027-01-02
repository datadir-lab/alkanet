// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A chat deleted on one own device is deleted on all, and does not come back from a device that was offline
//! (spec about several devices, section 5). Only our own listed devices change or delete our chats, and what
//! they share survives a restart.

use crate::people::*;
use crate::syncing::{World, mode, once, unread};
use alkanet_crypto_core::Identity;
use alkanet_envelope_core::{Between, Body, Envelope, EventId, Setting};
use alkanet_routes_core::Mode::{Fast, Private};

fn has_ben(someone: &Someone) -> bool {
    someone.client.contacts().contains_key(&BEN)
}

fn is_added(envelope: &Envelope) -> bool {
    matches!(body(envelope), Body::Between(between) if matches!(*between, Between::ContactAdded { .. }))
}

#[test]
fn a_deleted_chat_is_gone_on_every_device_and_an_offline_one_does_not_bring_it_back() {
    let mut world = World::new();
    world.ana.client.forget(BEN).expect("it works");
    let forgotten = world.ana.exchange(Vec::new());
    world.laptop.restart(|_| {});
    let added = world.laptop.exchange(Vec::new());
    assert!(
        added.iter().any(is_added),
        "a start tells about contacts again"
    );
    world.ana.restart(|_| {});
    world.ana.exchange(added);
    assert!(
        !has_ben(&world.ana),
        "the phone remembers that it deleted the chat"
    );
    world.laptop.exchange(forgotten);
    world.travel(8, once);
    assert!(!has_ben(&world.ana) && !has_ben(&world.laptop));
}

#[test]
fn meeting_again_after_deleting_adds_the_contact_on_every_device() {
    let mut world = World::new();
    world.ana.client.forget(BEN).expect("it works");
    world.ben.client.forget(ANA).expect("it works");
    world.travel(8, once);
    assert!(!has_ben(&world.laptop));
    let invite = world.ana.invite();
    assert_eq!(world.ben.accept(&invite), Ok(ANA));
    world.travel(4, once);
    assert_eq!(world.ana.allow(BEN), Ok(()));
    world.travel(12, once);
    assert!(has_ben(&world.laptop), "a newer meeting counts");
}

/// Events that only our own devices may send: from Ben, a contact, and from Eve, whom nobody listed.
fn hostile() -> [(Identity, Between); 4] {
    let settings = Between::Settings {
        chat: BEN.0,
        setting: Setting::Name("Eve".to_owned()),
        version: vec![(BEN.0, 9)],
    };
    [
        (BEN, settings.clone()),
        (
            BEN,
            Between::Forgotten {
                chat: BEN.0,
                at: u64::MAX,
            },
        ),
        (
            BEN,
            Between::Read {
                chat: BEN.0,
                ids: vec![EventId([1; 16])],
            },
        ),
        (EVE, settings),
    ]
}

#[test]
fn chats_change_only_through_our_own_listed_devices() {
    let mut world = World::new();
    let names = |world: &World| {
        [&world.ana, &world.laptop].map(|it| it.client.contacts()[&BEN].name.clone())
    };
    let unreadable = |world: &World| {
        let both = [&world.ana, &world.laptop];
        both.iter()
            .map(|it| it.client.contacts()[&BEN].unreadable)
            .sum::<u32>()
    };
    let (names_before, before) = (names(&world), unreadable(&world));
    for number in 0..8 {
        world
            .ben
            .write(ANA, &format!("carrier {number}"))
            .expect("it works");
    }
    let sent = world.ben.exchange_at_once(Vec::new());
    let carriers: Vec<&Envelope> = sent
        .iter()
        .filter(|it| matches!(body(it), Body::Text(_)))
        .collect();
    let forged: Vec<Envelope> = hostile()
        .into_iter()
        .zip(carriers)
        .map(|((from, between), carrier)| {
            forge(carrier, from, carrier, Body::Between(Box::new(between)))
        })
        .collect();
    world.ana.exchange(forged.clone());
    world.laptop.exchange(forged);
    assert!(
        has_ben(&world.ana) && has_ben(&world.laptop),
        "nobody else deletes our chats"
    );
    assert_eq!(names(&world), names_before, "nor changes them");
    assert_eq!(
        unreadable(&world),
        before + 4,
        "each is counted as unreadable"
    );
}

#[test]
fn versions_and_early_read_messages_survive_a_restart() {
    let mut world = World::new();
    world
        .laptop
        .client
        .set_mode(BEN, Private)
        .expect("it works");
    world.travel(4, once);
    world.ana.restart(|_| {});
    world.ana.client.set_mode(BEN, Fast).expect("it works");
    world.travel(4, once);
    assert_eq!(
        [mode(&world.ana), mode(&world.laptop)],
        [Fast, Fast],
        "the phone knew the laptop's change"
    );

    let mut held = Vec::new();
    for text in ["one", "two"] {
        world.ben.write(ANA, text).expect("it works");
        held.extend(world.ben.exchange(Vec::new()));
    }
    held.extend(world.ana.exchange(held.clone()));
    world.ana.client.mark_read(BEN).expect("it works");
    held.extend(world.ana.exchange(Vec::new()));
    let (read, messages): (Vec<_>, Vec<_>) = held.into_iter().partition(
        |it| matches!(body(it), Body::Between(between) if matches!(*between, Between::Read { .. })),
    );
    world.laptop.exchange(read);
    world.laptop.restart(|_| {});
    world.laptop.exchange(messages);
    assert_eq!(world.laptop.texts(BEN).len(), 2);
    assert_eq!(unread(&world.laptop), 0);
}
