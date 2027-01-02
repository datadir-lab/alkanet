// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Our own devices tell each other about contacts whose accounts are too large for one event, in parts. Only our
//! own listed devices may do so. See the threats "a contact fills memory or mixes accounts with parts of a proof" and
//! "a device of our own account or of a contact is added or shown by someone else".

use crate::devices::{second_device, travel};
use crate::parts::{grow, parts_in};
use crate::people::*;
use crate::plain::real_sizes;
use alkanet_crypto_core::Identity;
use alkanet_envelope_core::{Between, Body, Envelope, EventId, Known, Writer, split};
use std::cmp::Reverse;
use std::collections::BTreeSet;

const ANA_LAPTOP: Identity = Identity([21; 33]);
const CARA: Identity = Identity([4; 33]);
const DAN: Identity = Identity([5; 33]);
/// 20 changes, and a list with 5 devices.
const LARGE: Option<Known> = Some(Known {
    term: 20,
    number: 1,
});

/// Ana meets each of `others`, whose accounts changed 20 times and have 5 devices (about 140 KB), and learns them.
fn ana_knows_large(others: &[Identity]) -> (Someone, Vec<Someone>) {
    let mut ana = Someone::new(ANA);
    let mut met = Vec::new();
    for id in others {
        let mut other = Someone::new(*id);
        meet(&mut ana, &mut other, ANA);
        grow(&mut other, 20, 5);
        ana.write(*id, "hi").expect("it is a contact");
        let parts = parts_in(&other.exchange(ana.exchange(Vec::new())));
        assert_eq!(parts.len(), 3, "about 140 KB in parts of 64 KB");
        ana.exchange(parts);
        assert_eq!(ana.client.contacts()[id].known_list(), LARGE);
        met.push(other);
    }
    (ana, met)
}

/// Ana adds her laptop, and tells it about her contacts, with `relay` deciding how envelopes arrive.
fn laptop_of(ana: &mut Someone, relay: impl Fn(Vec<Envelope>) -> Vec<Envelope>) -> Someone {
    let mut laptop = second_device(ana, ANA_LAPTOP);
    travel(&mut [ana, &mut laptop], 6, relay);
    laptop
}

fn part_of(envelope: &Envelope) -> Option<(u8, EventId)> {
    match body(envelope) {
        Body::AccountPart(part) => Some((part.part, part.of)),
        _ => None,
    }
}

/// Parts arrive last, the last part of every whole first, and the wholes mixed.
fn interleaved_and_reversed(envelopes: Vec<Envelope>) -> Vec<Envelope> {
    let (mut parts, rest): (Vec<_>, Vec<_>) = envelopes
        .into_iter()
        .partition(|envelope| part_of(envelope).is_some());
    parts.sort_by_key(|envelope| part_of(envelope).map(|(part, of)| (Reverse(part), of.0)));
    rest.into_iter().chain(parts).collect()
}

fn in_order(envelopes: Vec<Envelope>) -> Vec<Envelope> {
    envelopes
}

fn reversed(mut envelopes: Vec<Envelope>) -> Vec<Envelope> {
    envelopes.reverse();
    envelopes
}

#[test]
fn a_contact_with_5_devices_and_20_changes_reaches_our_other_device_in_any_order() {
    real_sizes();
    for relay in [in_order, reversed] {
        let (mut ana, _) = ana_knows_large(&[BEN]);
        let laptop = laptop_of(&mut ana, relay);
        assert_eq!(laptop.client.contacts()[&BEN].known_list(), LARGE);
        assert_eq!(laptop.account_of(BEN), ana.account_of(BEN));
        assert_eq!(laptop.client.joining(), 0, "nothing is left in memory");
    }
}

#[test]
fn one_own_device_tells_about_several_large_contacts_at_once() {
    real_sizes();
    let (mut ana, _) = ana_knows_large(&[BEN, CARA, DAN]);
    let mut laptop = second_device(&mut ana, ANA_LAPTOP);
    // Nothing arrives until Ana's phone has sent everything.
    let held: Vec<Envelope> = (0..6).flat_map(|_| ana.exchange(Vec::new())).collect();
    let parts: Vec<_> = held.iter().filter_map(part_of).collect();
    let wholes: BTreeSet<_> = parts.iter().map(|(_, of)| of.0).collect();
    assert_eq!(
        (parts.len(), wholes.len()),
        (9, 3),
        "three contacts in three parts each"
    );
    laptop.exchange(interleaved_and_reversed(held));
    for contact in [BEN, CARA, DAN] {
        assert_eq!(laptop.client.contacts()[&contact].known_list(), LARGE);
    }
    assert_eq!(laptop.client.joining(), 0, "nothing is left in memory");
}

/// The parts of Dan, a person whom Ana never met, as Ana's own device would send them.
fn dan_in_parts() -> Vec<Body> {
    let mut dan = Someone::new(DAN);
    grow(&mut dan, 20, 5);
    let proof = dan.client.account_proof().encode();
    let account = Writer::new().byte(0).number(u64::MAX).sized(&proof);
    let added = Between::ContactAdded {
        chat: DAN.0,
        name: "Dan".to_owned(),
        account: account.finish(),
        met: 1,
    };
    let parts = split(&Body::Between(Box::new(added)), EventId([8; 16]));
    let parts = parts.expect("it can be split").into_iter();
    parts.map(Body::AccountPart).collect()
}

#[test]
fn a_contact_in_parts_counts_only_from_our_own_devices() {
    real_sizes();
    let (mut ana, mut met) = ana_knows_large(&[BEN]);
    let mut laptop = laptop_of(&mut ana, in_order);
    let dan = dan_in_parts();
    assert_eq!(dan.len(), 3);

    // From Ben, a contact.
    met[0].write(ANA, "carrier").expect("Ana is known");
    let sent = met[0].exchange_at_once(Vec::new());
    let carriers = sent.iter().filter(|it| matches!(body(it), Body::Text(_)));
    let forged: Vec<Envelope> = carriers
        .flat_map(|carrier| {
            dan.iter()
                .map(|part| forge(carrier, BEN, carrier, part.clone()))
        })
        .collect();
    let before = ana.client.contacts()[&BEN].unreadable;
    ana.exchange(forged);
    assert!(!ana.client.contacts().contains_key(&DAN));
    assert!(
        ana.client.contacts()[&BEN].unreadable > before,
        "it is counted as unreadable"
    );

    // From a stranger, with one of Ana's invites.
    let mut eve = Someone::new(EVE);
    eve.accept(&ana.invite()).expect("it works");
    let hello = eve.exchange(Vec::new()).remove(0);
    let forged = dan
        .iter()
        .map(|part| forge(&hello, EVE, &hello, part.clone()));
    ana.exchange(forged.collect());
    assert!(!ana.client.contacts().contains_key(&DAN));
    assert!(!ana.client.contacts().contains_key(&EVE));
    assert_eq!(ana.client.joining(), 0, "nothing is left in memory");

    // The same parts from Ana's own phone reach her laptop.
    ana.write(BEN, "carrier").expect("Ben is known");
    let sent = ana.exchange_at_once(Vec::new());
    let is_copy = |it: &&Envelope| matches!(body(it), Body::Between(_));
    let carrier = sent.iter().find(is_copy).expect("a copy for the laptop");
    let forged = dan
        .iter()
        .map(|part| forge(carrier, ANA, carrier, part.clone()));
    laptop.exchange(forged.collect());
    assert_eq!(laptop.client.contacts()[&DAN].known_list(), LARGE);
}
