// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The main device removes a device (spec about several devices, sections 6 and 10). Ana has a phone (main), a
//! laptop and a tablet, and writes with Ben and Cleo. She removes the laptop.

use crate::devices::{chat, second_device, travel};
use crate::people::*;
use alkanet_crypto_core::Identity;
use alkanet_envelope_core::{Between, Body, Envelope};
use alkanet_identity_core::Introduction;
use alkanet_messaging_core::CommandError;

const LAPTOP: Identity = Identity([21; 33]);
const TABLET: Identity = Identity([23; 33]);
const CLEO: Identity = Identity([4; 33]);

fn once(envelopes: Vec<Envelope>) -> Vec<Envelope> {
    envelopes
}

struct World {
    ana: Someone,
    laptop: Someone,
    tablet: Someone,
    ben: Someone,
    cleo: Someone,
}

impl World {
    fn new() -> Self {
        let mut ana = Someone::new(ANA);
        let laptop = second_device(&mut ana, LAPTOP);
        let mut world = Self {
            laptop,
            tablet: Someone::new(TABLET),
            ben: Someone::new(BEN),
            cleo: Someone::new(CLEO),
            ana,
        };
        world.travel(4, once);
        world.tablet = second_device(&mut world.ana, TABLET);
        world.travel(8, once);
        for guest in [BEN, CLEO] {
            let invite = world.ana.invite();
            assert_eq!(world.guest(guest).accept(&invite), Ok(ANA));
            world.travel(4, once);
            assert_eq!(world.ana.allow(guest), Ok(()));
            world.travel(12, once);
        }
        world
    }

    fn guest(&mut self, who: Identity) -> &mut Someone {
        if who == BEN {
            &mut self.ben
        } else {
            &mut self.cleo
        }
    }

    fn travel(&mut self, rounds: usize, relay: impl Fn(Vec<Envelope>) -> Vec<Envelope>) {
        let Self {
            ana,
            laptop,
            tablet,
            ben,
            cleo,
        } = self;
        travel(&mut [ana, laptop, tablet, ben, cleo], rounds, relay);
    }

    fn remove_laptop(&mut self) {
        let removed = self
            .ana
            .act(|client, moment| client.remove_device(LAPTOP, moment));
        assert_eq!(removed, Ok(()));
    }
}

/// How many copies of a text leave: one for each device that gets it.
fn copies_of_text(someone: &mut Someone, to: Identity, text: &str) -> usize {
    someone.write(to, text).expect("it works");
    let sent = someone.exchange_at_once(Vec::new());
    let is_text = |envelope: &&Envelope| match body(envelope) {
        Body::Text(it) => it == text,
        // The copy for our own other devices.
        Body::Between(between) => {
            matches!(*between, Between::OwnCopy { body, .. } if *body == Body::Text(text.to_owned()))
        }
        _ => false,
    };
    sent.iter().filter(is_text).count()
}

/// The lists that Ana's phone sent, with `change` applied to each.
fn lists(sent: &[Envelope], change: impl Fn(&mut Introduction)) -> Vec<Envelope> {
    let shown = sent.iter().filter_map(|envelope| match body(envelope) {
        Body::Account(bytes) => Some((envelope, bytes)),
        _ => None,
    });
    let changed = shown.map(|(envelope, bytes)| {
        let mut introduction = Introduction::decode(&bytes).expect("it is valid");
        change(&mut introduction);
        forge(
            envelope,
            ANA,
            envelope,
            Body::Account(introduction.encode()),
        )
    });
    changed.collect()
}

#[test]
fn own_devices_learn_a_new_list_and_stop_writing_to_a_removed_device() {
    let mut world = World::new();
    assert_eq!(
        world.laptop.client.account_proof(),
        world.ana.client.account_proof(),
        "the laptop lists the tablet"
    );
    assert_eq!(
        copies_of_text(&mut world.tablet, BEN, "before"),
        3,
        "Ben, the phone and the laptop"
    );
    world.remove_laptop();
    world.travel(8, once);
    assert_eq!(
        world.tablet.client.account_proof(),
        world.ana.client.account_proof()
    );
    assert_eq!(
        copies_of_text(&mut world.tablet, BEN, "after"),
        2,
        "Ben and the phone"
    );
    assert_eq!(
        copies_of_text(&mut world.ana, BEN, "from the phone"),
        2,
        "Ben and the tablet"
    );
}

#[test]
fn contacts_forget_a_removed_device_also_after_a_restart() {
    let mut world = World::new();
    assert_eq!(copies_of_text(&mut world.ben, ANA, "before"), 3);
    world
        .laptop
        .write(BEN, "late from the laptop")
        .expect("it works");
    let late = world.laptop.exchange_at_once(Vec::new());
    world.remove_laptop();
    // Until Ben has the new list, the laptop still gets what he writes (spec, section 6).
    assert_eq!(copies_of_text(&mut world.ben, ANA, "not yet"), 3);
    world.travel(8, once);
    assert_eq!(
        copies_of_text(&mut world.ben, ANA, "after"),
        2,
        "the phone and the tablet"
    );
    world.ben.restart(|_| {});
    assert_eq!(
        copies_of_text(&mut world.ben, ANA, "restarted"),
        2,
        "nothing of the laptop came back"
    );
    // What the laptop sealed before is not read any more, by a contact or by an own device.
    world.travel(4, |envelopes| {
        envelopes.into_iter().chain(late.clone()).collect()
    });
    assert!(!chat(&world.ben, ANA).contains(&"late from the laptop"));
    assert!(!chat(&world.tablet, BEN).contains(&"late from the laptop"));
}

#[test]
fn the_removed_device_stops_writing_and_keeps_its_chats() {
    let mut world = World::new();
    world.ben.write(ANA, "to all of Ana").expect("it works");
    world.travel(8, once);
    world.remove_laptop();
    world.travel(8, once);
    assert!(world.laptop.client.is_removed());
    assert_eq!(
        world.laptop.write(BEN, "still here?"),
        Err(CommandError::Removed)
    );
    assert!(
        chat(&world.laptop, BEN).contains(&"to all of Ana"),
        "what it had stays readable"
    );
    world.laptop.restart(|_| {});
    assert!(world.laptop.client.is_removed(), "it survives a restart");
    assert_eq!(
        world.laptop.write(BEN, "and now?"),
        Err(CommandError::Removed)
    );
    assert!(
        world.laptop.exchange(Vec::new()).is_empty(),
        "it sends nothing"
    );
}

#[test]
fn a_forged_or_replayed_removal_is_ignored() {
    let mut world = World::new();
    let before = world.laptop.client.account_proof().clone();
    world.remove_laptop();
    let sent = world.ana.exchange_at_once(Vec::new());
    let forged = lists(&sent, |introduction| {
        introduction.proof.list.issue.number += 1;
    });
    let replayed = lists(&sent, |introduction| introduction.proof = before.clone());
    world
        .laptop
        .exchange(forged.into_iter().chain(replayed).collect());
    assert!(
        !world.laptop.client.is_removed(),
        "only a valid, newer list counts"
    );
    assert_eq!(world.laptop.client.account_proof(), &before);
    world.laptop.exchange(sent);
    assert!(world.laptop.client.is_removed());
}

#[test]
fn an_old_list_does_not_bring_the_removed_device_back() {
    let mut world = World::new();
    let old = world.ana.client.account_proof().clone();
    world.remove_laptop();
    let sent = world.ana.exchange_at_once(Vec::new());
    let replayed = lists(&sent, |introduction| introduction.proof = old.clone());
    world.travel(8, |envelopes| {
        envelopes.into_iter().chain(sent.clone()).collect()
    });
    let unreadable = world.ben.client.contacts()[&ANA].unreadable;
    // A relay, or the removed laptop, shows the old list again (T31).
    world.travel(4, |envelopes| {
        envelopes.into_iter().chain(replayed.clone()).collect()
    });
    assert_eq!(world.ben.client.contacts()[&ANA].unreadable, unreadable);
    assert_eq!(copies_of_text(&mut world.ben, ANA, "after"), 2);
}

#[test]
fn the_main_device_counts_the_contacts_who_have_the_new_list() {
    let mut world = World::new();
    world.remove_laptop();
    assert_eq!(world.ana.client.list_reach(), (0, 2));
    world.travel(8, once);
    world.ben.write(ANA, "I have it").expect("it works");
    world.travel(8, once);
    assert_eq!(world.ana.client.list_reach(), (1, 2));
    world.cleo.write(ANA, "me too").expect("it works");
    world.travel(8, once);
    assert_eq!(world.ana.client.list_reach(), (2, 2));
    world.ana.restart(|_| {});
    assert_eq!(
        world.ana.client.list_reach(),
        (2, 2),
        "what they named is saved"
    );
}

#[test]
fn the_new_list_gets_through_a_relay_that_drops_it_and_to_a_device_that_was_away() {
    let mut world = World::new();
    world.remove_laptop();
    let sent = world.ana.exchange_at_once(Vec::new());
    world.tablet.exchange(sent.clone());
    // The relay loses the lists for Ben and Cleo, and the laptop is away.
    let lost = |envelope: &Envelope| matches!(body(envelope), Body::Account(_));
    let rest: Vec<Envelope> = sent.iter().filter(|it| !lost(it)).cloned().collect();
    let World {
        ana,
        tablet,
        ben,
        cleo,
        laptop,
    } = &mut world;
    travel(&mut [ana, tablet, ben, cleo], 8, |envelopes| {
        envelopes.into_iter().chain(rest.clone()).collect()
    });
    assert_eq!(
        copies_of_text(ben, ANA, "which list?"),
        3,
        "Ben names the old list"
    );
    ben.restart(|_| {});
    ben.write(ANA, "again").expect("it works");
    // Ana hears that Ben names the old list, and shows the new one again.
    travel(&mut [ana, tablet, ben, cleo], 12, once);
    assert_eq!(copies_of_text(ben, ANA, "now"), 2);
    assert!(!laptop.client.is_removed(), "the laptop was away");
    laptop.exchange(sent);
    assert!(laptop.client.is_removed(), "it learns when it comes back");
}
