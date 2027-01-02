// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Own devices keep each other up to date about chats (spec about several devices, section 5): what was read,
//! the settings, and deleted chats. If two devices change the mode at once, the stricter one wins.

use crate::devices::{second_device, travel};
use crate::people::*;
use alkanet_crypto_core::Identity;
use alkanet_envelope_core::{Between, Body, Envelope};
use alkanet_messaging_core::Label;
use alkanet_routes_core::Mode::{self, Fast, Private};

pub const ANA_LAPTOP: Identity = Identity([21; 33]);
const DAY: u64 = 24 * 3_600_000;

pub fn once(envelopes: Vec<Envelope>) -> Vec<Envelope> {
    envelopes
}

/// Ana with a phone and a laptop, and Ben with one device.
pub struct World {
    pub ana: Someone,
    pub laptop: Someone,
    pub ben: Someone,
}

impl World {
    pub fn new() -> Self {
        let mut ana = Someone::new(ANA);
        let laptop = second_device(&mut ana, ANA_LAPTOP);
        let mut world = Self {
            ana,
            laptop,
            ben: Someone::new(BEN),
        };
        world.travel(4, once);
        let invite = world.ana.invite();
        assert_eq!(world.ben.accept(&invite), Ok(ANA));
        world.travel(4, once);
        assert_eq!(world.ana.allow(BEN), Ok(()));
        world.travel(12, once);
        assert!(world.laptop.client.contacts().contains_key(&BEN));
        world
    }

    pub fn travel(&mut self, rounds: usize, relay: impl Fn(Vec<Envelope>) -> Vec<Envelope>) {
        let Self { ana, laptop, ben } = self;
        travel(&mut [ana, laptop, ben], rounds, relay);
    }
}

pub fn unread(someone: &Someone) -> usize {
    someone.client.contacts()[&BEN].unread()
}

pub fn mode(someone: &Someone) -> Mode {
    someone.client.contacts()[&BEN].mode
}

fn reads(sent: &[Envelope]) -> usize {
    let is_read = |envelope: &&Envelope| matches!(body(envelope), Body::Between(between) if matches!(*between, Between::Read { .. }));
    sent.iter().filter(is_read).count()
}

#[test]
fn what_is_read_on_one_device_is_read_on_the_other() {
    let mut world = World::new();
    world
        .laptop
        .client
        .label(BEN, Label::Unread, true)
        .expect("it works");
    for text in ["one", "two", "three"] {
        world.ben.write(ANA, text).expect("it works");
    }
    world.travel(8, once);
    assert_eq!(unread(&world.laptop), 3);
    world.ana.client.mark_read(BEN).expect("it works");
    world.travel(4, once);
    assert_eq!(unread(&world.laptop), 0);
    let labels = world.laptop.client.contacts()[&BEN].labels;
    assert!(!labels.has(Label::Unread), "the label is gone too");
}

/// The laptop is away for three days while Ben writes 20 messages and Ana reads them, then gets everything.
fn away_while_ana_reads(order: fn(Vec<Envelope>) -> Vec<Envelope>) {
    let mut world = World::new();
    let mut held = Vec::new();
    for number in 0..20 {
        world
            .ben
            .write(ANA, &format!("message {number}"))
            .expect("it works");
        held.extend(world.ben.exchange(Vec::new()));
    }
    let to_phone: Vec<Envelope> = held.clone();
    held.extend(world.ana.exchange(to_phone));
    assert_eq!(unread(&world.ana), 20);
    world.ana.client.mark_read(BEN).expect("it works");
    held.extend(world.ana.exchange(Vec::new()));
    assert_eq!(reads(&held), 1);
    world.laptop.now += 3 * DAY;
    world.laptop.exchange(order(held));
    assert_eq!(world.laptop.texts(BEN).len(), 20);
    assert_eq!(unread(&world.laptop), 0);
}

#[test]
fn a_device_away_for_days_counts_nothing_as_unread_in_any_order() {
    away_while_ana_reads(once);
    away_while_ana_reads(|mut envelopes| {
        envelopes.reverse();
        envelopes
    });
    away_while_ana_reads(|envelopes| {
        let (mut read, rest): (Vec<_>, Vec<_>) = envelopes
            .into_iter()
            .partition(|it| reads(std::slice::from_ref(it)) == 1);
        read.extend(rest);
        read
    });
    away_while_ana_reads(|envelopes| {
        let (even, odd): (Vec<_>, Vec<_>) = envelopes
            .into_iter()
            .enumerate()
            .partition(|(at, _)| at % 2 == 0);
        odd.into_iter().chain(even).map(|(_, it)| it).collect()
    });
}

#[test]
fn a_message_that_the_reading_device_never_had_stays_unread() {
    let mut world = World::new();
    world
        .ben
        .write(ANA, "only for the laptop")
        .expect("it works");
    let sent = world.ben.exchange(Vec::new());
    world.laptop.exchange(sent);
    assert_eq!(unread(&world.laptop), 1);
    world.ana.client.mark_read(BEN).expect("it works");
    let World { ana, laptop, .. } = &mut world;
    travel(&mut [ana, laptop], 4, once);
    assert_eq!(unread(&world.laptop), 1);
}

#[test]
fn read_events_are_sent_at_most_once_in_30_seconds() {
    let mut world = World::new();
    let mut told_at = Vec::new();
    for number in 0..24 {
        world
            .ben
            .write(ANA, &format!("message {number}"))
            .expect("it works");
        let sent = world.ben.exchange_at_once(Vec::new());
        // Ana looks at the chat every 10 seconds.
        world.ana.now += 10_000;
        let mut read = reads(&world.ana.exchange_at_once(sent));
        world.ana.client.mark_read(BEN).expect("it works");
        read += reads(&world.ana.exchange_at_once(Vec::new()));
        told_at.extend(std::iter::repeat_n(world.ana.now, read));
    }
    assert!(told_at.len() >= 2, "{told_at:?}");
    let pauses = told_at.windows(2).map(|pair| pair[1] - pair[0]);
    assert!(pauses.clone().all(|pause| pause >= 30_000), "{told_at:?}");
    world.ana.now += 30_000;
    world.travel(4, once);
    assert_eq!(unread(&world.ana), 0);
    assert_eq!(
        unread(&world.laptop),
        0,
        "everything read reached the laptop"
    );
}

/// Ana's phone and laptop change the mode while neither hears the other, then both hear everything.
fn concurrent(phone: Mode, laptop: Mode, start: Mode) -> World {
    let mut world = World::new();
    world.ana.client.set_mode(BEN, start).expect("it works");
    world.travel(4, once);
    world.ana.client.set_mode(BEN, phone).expect("it works");
    world.laptop.client.set_mode(BEN, laptop).expect("it works");
    let from_phone = world.ana.exchange(Vec::new());
    let from_laptop = world.laptop.exchange(Vec::new());
    world.laptop.exchange(from_phone);
    world.ana.exchange(from_laptop);
    world
}

#[test]
fn when_two_devices_change_the_mode_at_once_private_wins() {
    for start in [Fast, Private] {
        for (phone, laptop) in [(Fast, Private), (Private, Fast)] {
            let world = concurrent(phone, laptop, start);
            assert_eq!([mode(&world.ana), mode(&world.laptop)], [Private, Private]);
        }
    }
    let mut world = concurrent(Fast, Private, Fast);
    world.ana.client.set_mode(BEN, Fast).expect("it works");
    world.travel(4, once);
    assert_eq!(
        [mode(&world.ana), mode(&world.laptop)],
        [Fast, Fast],
        "a later change knows the private one, and stays"
    );
}
