// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What we ask relays, and what their answers mean.

use crate::{ANA, Ben, from, plain, text};
use alkanet_envelope_core::Envelope;
use alkanet_messaging_core::{Obstacle, State};
use alkanet_relays_core::{Refusal, Request as RelayRequest, Response};
use alkanet_routes_core::Mode::{Fast, Private};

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
            RelayRequest::Meet { .. } => panic!("writing a text joins no call"),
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
    for step in 0..20 {
        let start = ben.now;
        let looks = loop {
            let looks = ben.requests(&[Private]);
            if !looks.is_empty() {
                break looks;
            }
            ben.now += 100;
        };
        let pause = (ben.now - start) / 100;
        // In tenths of a second: 8 s, doubled after each empty answer up to 120 s, and up to as much again.
        let band = (80 << step.min(4)).min(1_200);
        assert!((band..=2 * band + 1).contains(&pause), "{step}: {pause}");
        pauses.insert(pause);
        ben.random.0 = ben.random.0.wrapping_mul(1_103).wrapping_add(4_409);
        ben.answer(looks[0].0, &Response::Empty);
    }
    assert!(pauses.len() > 5, "{pauses:?}");
}
