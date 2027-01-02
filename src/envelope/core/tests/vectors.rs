// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Committed bytes. If one of these fails, old and new versions no longer understand each other.

use alkanet_envelope_core::{
    About, Address, Between, Body, Envelope, Event, EventId, Known, Lists, Media,
};
use std::fmt::Write;

const EVENT: &str =
    "0000002401000102030405060708090a0b0c0d0e0f0000019b5a2c8d000100000000000000026869";
/// The same event in version 2, which names the lists that its author knows: 1/2 of the reader, 3/4 of its own.
const EVENT_WITH_LISTS: &str = "0000004402000102030405060708090a0b0c0d0e0f0000019b5a2c8d00\
                                00000000000000010000000000000002\
                                00000000000000030000000000000004\
                                0100000000000000026869";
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
        lists: None,
        body: Body::Text("hi".to_owned()),
    };
    let encoded = event.encode().unwrap();
    assert_eq!(encoded.len(), 256);
    assert_eq!(hex(&encoded).trim_end_matches('0'), EVENT);
}

#[test]
fn events_with_known_lists_keep_their_bytes() {
    let id = EventId(std::array::from_fn(|index| u8::try_from(index).unwrap()));
    let lists = Lists {
        yours: Known { term: 1, number: 2 },
        mine: Known { term: 3, number: 4 },
    };
    let event = Event {
        id,
        at: AT,
        lists: Some(lists),
        body: Body::Text("hi".to_owned()),
    };
    let encoded = event.encode().unwrap();
    assert_eq!(encoded.len(), 256);
    assert_eq!(hex(&encoded).trim_end_matches('0'), EVENT_WITH_LISTS);
    assert_eq!(Event::decode(&encoded), Ok(event));
}

#[test]
fn accounts_keep_their_bytes() {
    let start = "01000102030405060708090a0b0c0d0e0f0000019b5a2c8d00";
    let hello = Body::Hello {
        name: "Ana".to_owned(),
        relay: "r:1".to_owned(),
        reply_to: Address([0xCD; 32]),
        account: vec![7, 8],
    };
    let address = "cd".repeat(32);
    let hello_bytes =
        format!("040000000000000034{address}00000003723a3100000003416e61000000020708");
    for (body, bytes) in [
        (
            Body::Account(vec![7, 8]),
            "0500000000000000020708".to_owned(),
        ),
        (hello, hello_bytes),
    ] {
        let id = EventId(std::array::from_fn(|index| u8::try_from(index).unwrap()));
        let encoded = Event {
            id,
            at: AT,
            lists: None,
            body,
        }
        .encode()
        .unwrap();
        assert!(hex(&encoded)[8..].starts_with(&format!("{start}{bytes}")));
    }
}

#[test]
fn pieces_keep_their_bytes() {
    for (kind, media) in [("09", Media::Picture), ("0a", Media::Voice)] {
        let event = Event {
            id: EventId([1; 16]),
            at: AT,
            lists: None,
            body: Body::Piece {
                media,
                of: EventId([0xAB; 16]),
                part: 2,
                parts: 3,
                bytes: vec![7, 8],
            },
        };
        let of = "ab".repeat(16);
        let expected = format!("{kind}0000000000000014{of}02030708");
        let encoded = hex(&event.encode().unwrap());
        assert!(encoded[8 + 50..].starts_with(&expected), "{encoded}");
    }
}

/// Kind 19, see ADR-0062. It always fills the largest size.
#[test]
fn a_picture_of_the_author_keeps_its_bytes() {
    let id = EventId(std::array::from_fn(|index| u8::try_from(index).unwrap()));
    let body = Body::Portrait(vec![0xff, 0xd8, 0xff]);
    let encoded = Event {
        id,
        at: AT,
        lists: None,
        body,
    }
    .encode()
    .unwrap();
    assert_eq!(encoded.len(), 65_536);
    let event = "0000002501000102030405060708090a0b0c0d0e0f0000019b5a2c8d00\
                 1300000000\
                 00000003ffd8ff";
    assert_eq!(hex(&encoded).trim_end_matches('0'), event);
}

#[test]
fn what_is_said_about_a_message_keeps_its_bytes() {
    let of = "ab".repeat(16);
    for (what, kind, length, text) in [
        (About::Reply("hi".to_owned()), "0b", "12", "6869"),
        (About::Reaction("!".to_owned()), "0c", "11", "21"),
        (About::Change("hi".to_owned()), "0d", "12", "6869"),
        (About::TakenBack, "0e", "10", ""),
    ] {
        let of_message = EventId([0xAB; 16]);
        let event = Event {
            id: EventId([1; 16]),
            at: AT,
            lists: None,
            body: Body::About {
                of: of_message,
                what,
            },
        };
        let expected = format!("{kind}00000000000000{length}{of}{text}");
        let encoded = hex(&event.encode().unwrap());
        assert!(encoded[8 + 50..].starts_with(&expected), "{encoded}");
    }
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
        lists: None,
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

/// Kinds 20, 21 and 22, between the devices of accounts with more than one device.
#[test]
fn events_between_devices_keep_their_bytes() {
    let bodies = [
        Body::Between(Box::new(Between::Invite {
            to: [3; 33],
            hops: 1,
            account: vec![4, 5],
            relay: "r".to_owned(),
            address: Address([11; 32]),
            keys: vec![6, 7, 8],
        })),
        Body::Between(Box::new(Between::OwnCopy {
            chat: [9; 33],
            body: Box::new(Body::Text("hi".to_owned())),
        })),
        Body::Between(Box::new(Between::ContactAdded {
            chat: [9; 33],
            name: "Ben".to_owned(),
            account: vec![10],
            met: 7,
        })),
    ];
    let mut found = Vec::new();
    for body in bodies {
        let event = Event {
            id: EventId([1; 16]),
            at: AT,
            lists: None,
            body,
        };
        let encoded = event.encode().unwrap();
        assert_eq!(Event::decode(&encoded), Ok(event));
        found.push(hex(&encoded).trim_end_matches('0').to_owned());
    }
    assert_eq!(found, BETWEEN_DEVICES);
}

#[test]
fn a_copy_for_own_devices_holds_only_what_is_written_in_chats() {
    for inner in [
        Body::Account(vec![1]),
        Body::Portrait(vec![1]),
        Body::Between(Box::new(Between::ContactAdded {
            chat: [9; 33],
            name: String::new(),
            account: Vec::new(),
            met: 0,
        })),
    ] {
        let event = Event {
            id: EventId([1; 16]),
            at: AT,
            lists: None,
            body: Body::Between(Box::new(Between::OwnCopy {
                chat: [9; 33],
                body: Box::new(inner),
            })),
        };
        assert!(event.encode().is_err());
    }
    let too_far = Body::Between(Box::new(Between::Invite {
        to: [3; 33],
        hops: alkanet_envelope_core::MAX_HOPS + 1,
        account: Vec::new(),
        relay: String::new(),
        address: Address([0; 32]),
        keys: Vec::new(),
    }));
    let event = Event {
        id: EventId([1; 16]),
        at: AT,
        lists: None,
        body: too_far,
    };
    assert!(event.encode().is_err());
}

/// A device invite for `[3; 33]`, passed on once, answered at relay "r" and mailbox `[11; 32]`; a copy of "hi" for the chat `[9; 33]`; the contact "Ben" added, met at 7.
const BETWEEN_DEVICES: [&str; 3] = [
    "0000007601010101010101010101010101010101010000019b5a2c8d0014000000000000005403\
     0303030303030303030303030303030303030303030303030303030303030303\
     0100000002040500000001720b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b\
     00000003060708",
    "0000004601010101010101010101010101010101010000019b5a2c8d00150000000000000024\
     090909090909090909090909090909090909090909090909090909090909090909\
     016869",
    "0000005701010101010101010101010101010101010000019b5a2c8d00160000000000000035\
     090909090909090909090909090909090909090909090909090909090909090909\
     0000000342656e000000010a0000000000000007",
];
