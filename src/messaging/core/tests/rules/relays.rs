// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What we ask relays, and what their answers mean.

use crate::{ANA, Ben, from, plain, text};
use alkanet_crypto_core::Moment;
use alkanet_envelope_core::{Address, Envelope};
use alkanet_messaging_core::{Client, Obstacle, State};
use alkanet_relays_core::{Refusal, Request as RelayRequest, Response};
use alkanet_routes_core::Mode::{Fast, Private};
use plain::Plain;
use std::collections::BTreeMap;

#[test]
fn a_message_is_tried_again_until_the_relay_takes_it() {
    let mut ben = Ben::new();
    ben.write("hello");
    ben.drop_off(&Response::Refused(Refusal::Full));
    assert_eq!(ben.due(&[Fast]).len(), 0, "not at once");
    ben.drop_off(&Response::Refused(Refusal::NoAccess));
    assert_eq!(ben.states(), [State::Waiting]);
    ben.drop_off(&Response::Done);
    assert_eq!(ben.states(), [State::Sent]);
}

#[test]
fn answers_that_come_late_or_twice_change_nothing() {
    let mut ben = Ben::new();
    ben.write("hello");
    let requests = ben.requests(&[Fast]);
    ben.now += 60_000;
    assert!(!ben.due(&[Fast]).is_empty(), "Ben gave up and tries again");
    for (id, _) in requests {
        ben.answer(id, &Response::Done);
    }
    assert_eq!(ben.states(), [State::Waiting]);
}

#[test]
fn an_envelope_is_confirmed_so_that_the_relay_can_delete_it() {
    let mut ben = Ben::new();
    ben.receive(from(ANA, text()));
    ben.now += 60_000;
    let confirms = |(_, request): &(u64, RelayRequest)| {
        matches!(request, RelayRequest::Next { done: Some(1), .. })
    };
    assert!(ben.requests(&[Fast]).iter().any(confirms));
}

/// A new mailbox has other messages, and the old number could belong to one of them.
#[test]
fn nothing_is_confirmed_to_a_relay_that_lost_the_mailbox() {
    let mut ben = Ben::new();
    ben.receive(from(ANA, text()));
    for response in [Response::Refused(Refusal::NoAccess), Response::Done] {
        ben.now += 60_000;
        let (id, _) = ben.requests(&[Fast])[0];
        ben.answer(id, &response);
    }
    ben.now += 60_000;
    let (_, look) = &ben.requests(&[Fast])[0];
    assert!(
        matches!(look, RelayRequest::Next { done: None, .. }),
        "{look:?}"
    );
}

#[test]
fn a_relay_without_a_key_is_not_used() {
    let mut ben = Ben::with_relay("only.direct:1");
    assert_eq!(ben.client.obstacle(ANA), Some(Obstacle::OurRelay));
    ben.write("hello");
    let requests = ben.due(&[Fast, Private]);
    let hosts: Vec<_> = requests.iter().map(|request| &request.relay).collect();
    assert_eq!(hosts, ["Ana:1"], "only Ana's relay has a key");
}

/// Someone on the way claims that the relay took the message.
#[test]
fn an_answer_that_the_relay_did_not_give_counts_as_none() {
    let mut ben = Ben::new();
    ben.write("hello");
    let requests = ben.requests(&[Fast]);
    for sealed in ben.sent.values_mut() {
        sealed[0] ^= 1;
    }
    for (id, _) in requests {
        ben.answer(id, &Response::Done);
    }
    assert_eq!(ben.states(), [State::Waiting]);
}

#[test]
fn a_relay_without_an_onion_address_is_not_used_in_private_mode() {
    let mut ben = Ben::with_relay(&plain::relay("only.direct:1"));
    assert_eq!(ben.client.obstacle(ANA), None);
    ben.client.set_mode(ANA, Private).unwrap();
    assert_eq!(ben.client.obstacle(ANA), Some(Obstacle::OurRelay));
    ben.write("hello");
    let requests = ben.due(&[Fast, Private]);
    assert!(
        requests
            .iter()
            .all(|request| request.relay != "only.direct:1")
    );
    assert_ne!(requests.len(), 0, "Ana's relay has one");
}

/// Every contact has another mailbox, and each one is reached on its own path.
#[test]
fn requests_for_different_mailboxes_have_different_lanes() {
    let mut ben = Ben::new();
    ben.write("hello");
    let requests = ben.due(&[Fast]);
    let (first, second) = (&requests[0], &requests[1]);
    assert_eq!(requests.len(), 2, "one to look, one to drop off");
    assert_ne!(first.lane, second.lane);
    for request in &requests {
        let used = match plain::request(&request.bytes) {
            RelayRequest::Drop { envelope } => Envelope::decode(&envelope).unwrap().to,
            RelayRequest::Open { address, .. }
            | RelayRequest::Next { address, .. }
            | RelayRequest::Show { address, .. }
            | RelayRequest::Look { address } => address,
        };
        assert_eq!(request.lane, used);
    }
    ben.now += 60_000;
    let again = ben.due(&[Fast]);
    assert_eq!((first.lane, second.lane), (again[0].lane, again[1].lane));
}

/// Otherwise the relay sees the same rhythm at all our mailboxes.
#[test]
fn looks_through_tor_are_not_regular() {
    let mut ben = Ben::new();
    ben.client.set_mode(ANA, Private).unwrap();
    for (id, request) in ben.requests(&[Private]) {
        assert!(matches!(request, RelayRequest::Next { .. }));
        ben.answer(id, &Response::Empty);
    }
    let mut pauses = std::collections::BTreeSet::new();
    for _ in 0..20 {
        let start = ben.now;
        let looks = loop {
            let looks = ben.requests(&[Private]);
            if !looks.is_empty() {
                break looks;
            }
            ben.now += 100;
        };
        pauses.insert((ben.now - start) / 100);
        ben.random.0 = ben.random.0.wrapping_mul(1_103).wrapping_add(4_409);
        ben.answer(looks[0].0, &Response::Empty);
    }
    assert!(pauses.len() > 5, "{pauses:?}");
    assert!(pauses.iter().all(|pause| (80..=161).contains(pause)));
}

/// Lets `duration` milliseconds pass in steps of 100 ms. Opening a mailbox and dropping a message off work,
/// and each look into a mailbox gets the answer from `respond`, which learns the mailbox and the time since
/// the start. Returns the pauses between the looks into each mailbox, in milliseconds.
fn pauses(
    ben: &mut Ben,
    duration: u64,
    mut respond: impl FnMut(&mut Ben, Address, u64) -> Response,
) -> BTreeMap<Address, Vec<u64>> {
    let start = ben.now;
    let mut looks: BTreeMap<Address, Vec<u64>> = BTreeMap::new();
    while ben.now < start + duration {
        for (id, request) in ben.requests(&[Fast]) {
            let response = match request {
                RelayRequest::Next { address, .. } => {
                    looks.entry(address).or_default().push(ben.now);
                    respond(ben, address, ben.now - start)
                }
                _ => Response::Done,
            };
            ben.answer(id, &response);
        }
        ben.now += 100;
    }
    let between = |times: Vec<u64>| times.windows(2).map(|pair| pair[1] - pair[0]).collect();
    looks
        .into_iter()
        .map(|(address, times)| (address, between(times)))
        .collect()
}

fn empty(_: &mut Ben, _: Address, _: u64) -> Response {
    Response::Empty
}

/// The pauses of a mailbox that only ever gets empty answers, in milliseconds.
fn backing_off(count: usize) -> Vec<u64> {
    let doubling = [2_000, 4_000, 8_000, 16_000].into_iter();
    doubling
        .chain(std::iter::repeat(30_000))
        .take(count)
        .collect()
}

/// Looking every 2 s for ever costs battery, data and relays 43,200 requests a day per contact.
#[test]
fn an_idle_mailbox_is_looked_into_less_and_less_often() {
    let mut ben = Ben::new();
    let pauses = pauses(&mut ben, 200_000, empty);
    assert_eq!(pauses[&ben.address], backing_off(9));
}

/// Only an envelope from the same mailbox makes us look quickly again. The relay saw the envelope anyway.
/// Anything else would show relays that work together when we are active, and with whom.
#[test]
fn a_message_makes_only_its_own_mailbox_look_quickly_again() {
    let mut ben = Ben::new();
    let moment = Moment {
        now: ben.now,
        random: &mut ben.random,
    };
    ben.client.invite("Cy", moment).expect("keys are made");
    let ana = ben.address;
    let mut sent = false;
    let pauses = pauses(&mut ben, 200_000, |_, address, since| {
        if address != ana || since < 100_000 || sent {
            return Response::Empty;
        }
        sent = true;
        let envelope = Envelope {
            to: ana,
            expires_at: u64::MAX,
            sealed: from(ANA, text()),
        };
        let envelope = envelope.encode().expect("small enough");
        Response::Envelope {
            number: 1,
            envelope,
        }
    });
    assert!(sent);
    let after = [100].into_iter().chain(backing_off(5));
    let expected: Vec<_> = backing_off(7).into_iter().chain(after).collect();
    assert_eq!(pauses[&ana], expected);
    let cy = pauses
        .keys()
        .find(|address| **address != ana)
        .expect("Cy's mailbox");
    assert_eq!(
        pauses[cy],
        backing_off(pauses[cy].len()),
        "Cy's mailbox is not affected"
    );
}

#[test]
fn writing_does_not_make_us_look_more_often() {
    let mut ben = Ben::new();
    let mut written = false;
    let pauses = pauses(&mut ben, 200_000, |ben, _, since| {
        if since >= 100_000 && !written {
            written = true;
            ben.write("hello");
        }
        Response::Empty
    });
    assert!(written);
    assert_eq!(pauses[&ben.address], backing_off(9));
    assert_eq!(ben.states(), [State::Sent]);
}

/// How long we wait is not saved. After a restart, we look quickly again, and the saved data stays the same.
#[test]
fn a_restart_looks_quickly_again_and_saves_nothing_new() {
    let mut ben = Ben::new();
    pauses(&mut ben, 1_000, empty);
    let before = ben.client.everything().expect("keys can be written");
    pauses(&mut ben, 100_000, empty);
    let saved = ben.client.everything().expect("keys can be written");
    assert_eq!(saved, before, "backing off changes nothing that is saved");
    let moment = Moment {
        now: ben.now,
        random: &mut ben.random,
    };
    let restored = Client::<Plain>::restore(&saved, moment);
    ben.client = restored.expect("not damaged").expect("saved before");
    let pauses = pauses(&mut ben, 100_000, empty);
    assert_eq!(pauses[&ben.address], backing_off(6));
}
