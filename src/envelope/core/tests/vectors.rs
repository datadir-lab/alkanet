// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Committed bytes. If one of these fails, old and new versions no longer understand each other.

use alkanet_envelope_core::{Address, Body, Envelope, Event, EventId};
use std::fmt::Write;

const EVENT: &str =
    "0000002401000102030405060708090a0b0c0d0e0f0000019b5a2c8d000100000000000000026869";
const ENVELOPE: &str = "01abababababababababababababababababababababababababababababababab\
                        0000019b5a2c8d0000000003010203";
const AT: u64 = 0x0000_019B_5A2C_8D00;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").expect("text grows");
        text
    })
}

#[test]
fn events_keep_their_bytes() {
    let id = EventId(std::array::from_fn(|index| u8::try_from(index).unwrap()));
    let event = Event {
        id,
        at: AT,
        body: Body::Text("hi".to_owned()),
    };
    let encoded = event.encode().unwrap();
    assert_eq!(encoded.len(), 256);
    assert_eq!(hex(&encoded).trim_end_matches('0'), EVENT);
}

#[test]
fn envelopes_keep_their_bytes() {
    let envelope = Envelope {
        to: Address([0xAB; 32]),
        expires_at: AT,
        sealed: vec![1, 2, 3],
    };
    assert_eq!(hex(&envelope.encode().unwrap()), ENVELOPE);
}

/// Damages valid messages in every position. Decoding may fail, but must not panic, and whatever it
/// accepts must encode to the same bytes again.
#[test]
fn damaged_bytes_never_panic_and_have_one_form() {
    let event = Event {
        id: EventId([1; 16]),
        at: AT,
        body: Body::Text("hello".to_owned()),
    };
    let event = event.encode().unwrap();
    let envelope = Envelope {
        to: Address([2; 32]),
        expires_at: AT,
        sealed: vec![3; 40],
    };
    let envelope = envelope.encode().unwrap();
    for value in 0..=u8::MAX {
        for position in 0..event.len() {
            let mut damaged = event.clone();
            damaged[position] = value;
            if let Ok(decoded) = Event::decode(&damaged) {
                let again = decoded.encode();
                assert!(again.is_err() || again == Ok(damaged), "{decoded:?}");
            }
        }
        for position in 0..envelope.len() {
            let mut damaged = envelope.clone();
            damaged[position] = value;
            if let Ok(decoded) = Envelope::decode(&damaged) {
                assert_eq!(decoded.encode(), Ok(damaged));
            }
        }
    }
}
