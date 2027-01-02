// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! One account on several devices (spec about several devices, sections 5 and 10). Ana and Ben have two devices
//! each, and every device shows every message once, also their own sent ones.

use crate::people::*;
use crate::plain::{Plain, real_sizes};
use alkanet_crypto_core::Identity;
use alkanet_envelope_core::{Address, Between, Body, Envelope};
use alkanet_identity_core::LIST_COUNTS_FOR;
use alkanet_messaging_core::Client;
use alkanet_routes_core::Mode::Fast;

const ANA_LAPTOP: Identity = Identity([21; 33]);
const BEN_LAPTOP: Identity = Identity([22; 33]);
const DAY: u64 = 24 * 3_600_000;

/// Another device of the account of `main`. The main device adds it, and both get a session, as linking will.
pub fn second_device(main: &mut Someone, identity: Identity) -> Someone {
    let mut device = Someone::new(identity);
    let account = main.client.account_proof().account().cloned();
    let request = device.client.join_request(
        &account.expect("the test bed sets it up"),
        &mut device.random,
    );
    main.act(|client, moment| client.add_device(request, moment))
        .expect("it works");
    let proof = main.client.account_proof().clone();
    let profile = device.client.profile().clone();
    device.client = Client::member(Plain::new(identity), proof, profile, Fast).expect("it works");
    let offer = device.act(|client, moment| client.offer_own_device(main.client.me(), moment));
    main.act(|client, moment| {
        client.take_own_offer(offer.expect("the test bed sets it up"), moment)
    })
    .expect("it works");
    device
}

/// Lets envelopes travel between these devices, round by round, with `relay` deciding what arrives.
pub fn travel(
    devices: &mut [&mut Someone],
    rounds: usize,
    relay: impl Fn(Vec<Envelope>) -> Vec<Envelope>,
) {
    let mut pool = Vec::new();
    for _ in 0..rounds {
        let arriving = relay(core::mem::take(&mut pool));
        for device in devices.iter_mut() {
            pool.extend(device.exchange(arriving.clone()));
        }
    }
}

/// Everything in a chat, sent and received, in order.
pub fn chat(someone: &Someone, with: Identity) -> Vec<&str> {
    let messages = someone.client.contacts()[&with].messages.iter();
    messages.map(|message| message.text.as_str()).collect()
}

/// Everything arrives once, in order.
fn once(envelopes: Vec<Envelope>) -> Vec<Envelope> {
    envelopes
}

struct World {
    ana: Someone,
    ana_laptop: Someone,
    ben: Someone,
    ben_laptop: Someone,
}

impl World {
    /// Signatures as long as real ones, so that accounts have their real size.
    fn new() -> Self {
        real_sizes();
        let (mut ana, mut ben) = (Someone::new(ANA), Someone::new(BEN));
        let ana_laptop = second_device(&mut ana, ANA_LAPTOP);
        let ben_laptop = second_device(&mut ben, BEN_LAPTOP);
        let mut world = Self {
            ana,
            ana_laptop,
            ben,
            ben_laptop,
        };
        world.travel(4, once);
        // As `meet`, but whatever a device sends reaches every device.
        let invite = world.ana.invite();
        assert_eq!(world.ben.accept(&invite), Ok(ANA));
        world.travel(4, once);
        assert_eq!(world.ana.allow(BEN), Ok(()));
        world.travel(12, once);
        world
    }

    fn travel(&mut self, rounds: usize, relay: impl Fn(Vec<Envelope>) -> Vec<Envelope>) {
        let Self {
            ana,
            ana_laptop,
            ben,
            ben_laptop,
        } = self;
        travel(&mut [ana, ana_laptop, ben, ben_laptop], rounds, relay);
    }

    /// What each device shows in the chat with the other person, sorted.
    fn chats(&self) -> [Vec<&str>; 4] {
        let sorted = |mut texts: Vec<&'static str>| {
            texts.sort_unstable();
            texts
        };
        let shown =
            |someone: &Someone, with| sorted(chat(someone, with).into_iter().map(leak).collect());
        [
            shown(&self.ana, BEN),
            shown(&self.ana_laptop, BEN),
            shown(&self.ben, ANA),
            shown(&self.ben_laptop, ANA),
        ]
    }

    fn write_from_every_device(&mut self) {
        self.ana.write(BEN, "from Ana's phone").expect("it works");
        self.ana_laptop
            .write(BEN, "from Ana's laptop")
            .expect("it works");
        self.ben.write(ANA, "from Ben's phone").expect("it works");
        self.ben_laptop
            .write(ANA, "from Ben's laptop")
            .expect("it works");
    }
}

fn leak(text: &str) -> &'static str {
    Box::leak(text.to_owned().into_boxed_str())
}

const ALL: [&str; 4] = [
    "from Ana's laptop",
    "from Ana's phone",
    "from Ben's laptop",
    "from Ben's phone",
];

#[test]
fn every_device_shows_every_message_once() {
    let mut world = World::new();
    assert_eq!(
        world.ana_laptop.account_of(BEN),
        world.ana.account_of(BEN),
        "the laptop learned the contact"
    );
    world.write_from_every_device();
    world.travel(8, once);
    assert_eq!(
        world.chats(),
        [ALL.to_vec(), ALL.to_vec(), ALL.to_vec(), ALL.to_vec()]
    );
}

#[test]
fn repeated_and_reordered_copies_are_shown_once() {
    let mut world = World::new();
    world.write_from_every_device();
    let repeat_and_turn = |envelopes: Vec<Envelope>| {
        let mut twice: Vec<Envelope> = envelopes.iter().chain(&envelopes).cloned().collect();
        twice.reverse();
        twice
    };
    world.travel(8, repeat_and_turn);
    assert_eq!(
        world.chats(),
        [ALL.to_vec(), ALL.to_vec(), ALL.to_vec(), ALL.to_vec()]
    );
}

#[test]
fn a_device_that_was_away_for_three_days_catches_up() {
    let mut world = World::new();
    world
        .ana
        .write(BEN, "while the laptop sleeps")
        .expect("it works");
    let mut held = Vec::new();
    for _ in 0..8 {
        let World {
            ana,
            ana_laptop: _,
            ben,
            ben_laptop,
        } = &mut world;
        let mut sent = Vec::new();
        for device in [&mut *ana, &mut *ben, &mut *ben_laptop] {
            sent.extend(device.exchange(held.clone()));
        }
        held.extend(sent);
    }
    assert_eq!(
        chat(&world.ben, ANA),
        ["while the laptop sleeps"],
        "nobody waits for the laptop"
    );
    world.ana_laptop.now += 3 * DAY;
    let caught_up = world.ana_laptop.exchange(held);
    world.travel(4, |envelopes| {
        envelopes.into_iter().chain(caught_up.clone()).collect()
    });
    assert_eq!(chat(&world.ana_laptop, BEN), ["while the laptop sleeps"]);
}

#[test]
fn a_device_that_restarts_in_the_middle_keeps_its_sessions() {
    let mut world = World::new();
    world.ben_laptop.restart(|_| {});
    world.ana_laptop.restart(|_| {});
    world.write_from_every_device();
    world.travel(8, once);
    assert_eq!(
        world.chats(),
        [ALL.to_vec(), ALL.to_vec(), ALL.to_vec(), ALL.to_vec()]
    );
}

#[test]
fn an_event_from_a_device_that_is_not_listed_is_not_shown() {
    let mut world = World::new();
    world.ana_laptop.write(BEN, "real").expect("it works");
    let sent = world.ana_laptop.exchange_at_once(Vec::new());
    let to_ben = sent
        .iter()
        .find(|envelope| matches!(body(envelope), Body::Text(_)))
        .expect("it works");
    let forged = forge(
        to_ben,
        EVE,
        to_ben,
        Body::Text("from a device that is not listed".to_owned()),
    );
    let before = world.ben.client.contacts()[&ANA].unreadable
        + world.ben_laptop.client.contacts()[&ANA].unreadable;
    world.travel(4, |envelopes| {
        envelopes.into_iter().chain([forged.clone()]).collect()
    });
    let after = world.ben.client.contacts()[&ANA].unreadable
        + world.ben_laptop.client.contacts()[&ANA].unreadable;
    assert!(after > before, "it is counted as unreadable");
    let shown = [chat(&world.ben, ANA), chat(&world.ben_laptop, ANA)];
    assert!(
        shown
            .iter()
            .all(|texts| !texts.contains(&"from a device that is not listed"))
    );
}

#[test]
fn an_invite_with_keys_of_a_device_that_is_not_listed_is_refused() {
    let mut world = World::new();
    let mut eve = Someone::new(EVE);
    let keys = eve.invite().keys;
    let account = world.ana.account_of(BEN).expect("it works").0;
    let invite = Between::Invite {
        to: BEN.0,
        hops: 0,
        account: world.ben.account_of(ANA).expect("it works").0,
        relay: eve.client.profile().relay.clone(),
        address: Address([9; 32]),
        keys,
    };
    world.ana.write(BEN, "carrier").expect("it works");
    let sent = world.ana.exchange_at_once(Vec::new());
    let carrier = sent
        .iter()
        .find(|envelope| matches!(body(envelope), Body::Text(_)))
        .expect("it works");
    let forged = forge(carrier, ANA, carrier, Body::Between(Box::new(invite)));
    let answers = world.ben.exchange_at_once(vec![forged]);
    let to_eve = |envelope: &Envelope| envelope.to == Address([9; 32]);
    assert!(
        !answers.iter().any(to_eve),
        "Ben starts no session with a device that Ana's list does not name"
    );
    assert_ne!(account, Vec::<u8>::new());
}

#[test]
fn after_35_days_without_a_new_list_only_the_main_device_is_written_to() {
    let mut world = World::new();
    let texts = |sent: &[Envelope]| {
        sent.iter()
            .filter(|envelope| matches!(body(envelope), Body::Text(_)))
            .count()
    };
    world.ben.write(ANA, "fresh").expect("it works");
    let fresh = world.ben.exchange_at_once(Vec::new());
    assert_eq!(texts(&fresh), 2, "Ana's phone and laptop");
    world.ben.now += LIST_COUNTS_FOR + DAY;
    world.ben.write(ANA, "late").expect("it works");
    let late = world.ben.exchange_at_once(Vec::new());
    assert_eq!(texts(&late), 1, "only Ana's main device");
}
