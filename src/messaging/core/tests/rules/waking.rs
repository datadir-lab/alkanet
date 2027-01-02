// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! When there is work again: nothing happens before the moment that `next_due` names.

use crate::plain::{Counter, Plain};
use crate::{ANA, BEN, Ben, NOW, from, relay, text};
use alkanet_crypto_core::Moment;
use alkanet_envelope_core::Life;
use alkanet_messaging_core::{Client, Profile};
use alkanet_relays_core::{Refusal, Response};
use alkanet_routes_core::Mode::{self, Fast};

const DAY: u64 = 24 * 3_600_000;
/// More steps than any walk here needs. A walk that takes more does not get anywhere.
const MOST_STEPS: usize = 10_000;

/// Whatever `due` may touch.
struct Device<'a> {
    client: &'a mut Client<Plain>,
    random: &'a mut Counter,
    now: &'a mut u64,
}

impl Device<'_> {
    fn due(&mut self, routes: &[Mode]) -> usize {
        let moment = Moment {
            now: *self.now,
            random: &mut *self.random,
        };
        self.client.due(moment, routes).len()
    }

    /// Saves what changed, and says whether anything did.
    fn save(&mut self) -> bool {
        let changes = self.client.changes().expect("plain keys can be written");
        self.client.saved();
        !changes.is_empty()
    }

    /// Lets time pass until `until`, from one moment that `next_due` names to the next. Just before each, `due` sends
    /// nothing, changes nothing and uses no randomness. Returns how often it did something at such a moment.
    fn walk(&mut self, routes: &[Mode], until: u64) -> usize {
        let mut acted = 0;
        self.save();
        for _ in 0..MOST_STEPS {
            let next = self.client.next_due(routes);
            let quiet = next.map_or(until, |at| at.saturating_sub(1).min(until));
            if quiet >= *self.now {
                *self.now = quiet;
                let random = self.random.0;
                assert_eq!(self.due(routes), 0, "a request at {quiet}, before {next:?}");
                assert!(!self.save(), "a change at {quiet}, before {next:?}");
                assert_eq!(self.random.0, random, "randomness used at {quiet}");
            }
            let Some(at) = next.filter(|at| *at <= until) else {
                return acted;
            };
            *self.now = (*self.now).max(at);
            let random = self.random.0;
            let sent = self.due(routes);
            if sent > 0 || self.save() || self.random.0 != random {
                acted += 1;
            }
        }
        panic!("next_due does not get anywhere");
    }
}

impl Ben {
    fn device(&mut self) -> Device<'_> {
        Device {
            client: &mut self.client,
            random: &mut self.random,
            now: &mut self.now,
        }
    }
}

#[test]
fn a_new_client_is_quiet_until_it_looks_into_its_mailbox() {
    let mut ben = Ben::new();
    let until = ben.now + DAY;
    assert!(
        ben.device().walk(&[Fast], until) > 0,
        "Ben looks again and again"
    );
}

#[test]
fn someone_offline_with_nothing_to_do_has_nothing_due() {
    let mut ben = Ben::new();
    ben.device().save();
    assert_eq!(ben.client.next_due(&[]), None);
    ben.write("hello");
    ben.device().save();
    assert_eq!(
        ben.client.next_due(&[]),
        None,
        "the message waits for a route"
    );
    let until = ben.now + DAY;
    assert_eq!(ben.device().walk(&[], until), 0);
}

#[test]
fn a_waiting_message_is_tried_again_when_its_time_comes() {
    let mut ben = Ben::new();
    ben.write("hello");
    ben.drop_off(&Response::Refused(Refusal::Full));
    let until = ben.now + DAY;
    assert!(ben.device().walk(&[Fast], until) > 0);
}

#[test]
fn a_request_without_an_answer_is_given_up_in_time() {
    let mut ben = Ben::new();
    ben.write("hello");
    assert_ne!(ben.requests(&[Fast]), []);
    let sent = ben.now;
    assert_eq!(ben.client.next_due(&[]), Some(sent + 20_000));
    ben.device().walk(&[], sent + 20_000);
    assert_eq!(ben.client.next_due(&[]), None, "given up");
}

#[test]
fn a_fading_message_is_erased_in_time() {
    let mut ben = Ben::new();
    let moment = Moment {
        now: ben.now,
        random: &mut ben.random,
    };
    ben.client.set_life(ANA, Some(Life::Day), moment).unwrap();
    ben.write("soon gone");
    ben.device().save();
    let ends = ben.now + Life::Day.milliseconds();
    assert_eq!(ben.client.next_due(&[]), Some(ends));
    assert_eq!(ben.device().walk(&[], ends), 1, "erased");
    assert_eq!(ben.client.next_due(&[]), None);
}

#[test]
fn receipts_are_sent_in_time() {
    let mut ben = Ben::new();
    ben.receive(from(ANA, text()));
    let until = ben.now + DAY;
    assert!(ben.device().walk(&[], until) > 0, "receipts were written");
    assert_eq!(ben.client.next_due(&[]), None);
}

#[test]
fn keys_of_a_public_address_are_renewed_and_deleted_in_time() {
    let (mut random, mut now) = (Counter(0), NOW);
    let profile = Profile {
        name: "Ben".to_owned(),
        relay: relay("Ben"),
    };
    let moment = Moment {
        now,
        random: &mut random,
    };
    let mut client = Client::new(Plain::new(BEN), profile, Fast, moment);
    let moment = Moment {
        now,
        random: &mut random,
    };
    client.open_address(moment).expect("a new account");
    assert!(
        client.next_due(&[]) <= Some(now),
        "the card is signed at once"
    );
    let mut device = Device {
        client: &mut client,
        random: &mut random,
        now: &mut now,
    };
    // Keys are replaced after 7, 14 and 21 days. On day 21, the first ones have been replaced for 14 days and are
    // deleted. A signed card is not saved.
    let acted = device.walk(&[], NOW + 22 * DAY);
    assert_eq!(acted, 3, "three renewals");
    assert_eq!(client.key_sets(), 3, "four made, one deleted");
}
