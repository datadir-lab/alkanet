// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Committed bytes of what devices of one account tell each other. If one of these fails, old and new versions no
//! longer understand each other.

use alkanet_envelope_core::{About, Address, Between, Body, Event, EventId, Life, Media};
use std::fmt::Write;

const AT: u64 = 0x0000_019B_5A2C_8D00;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").expect("text grows");
        text
    })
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
            chain: None,
            body,
        };
        let encoded = event.encode().unwrap();
        assert_eq!(Event::decode(&encoded), Ok(event));
        found.push(hex(&encoded).trim_end_matches('0').to_owned());
    }
    assert_eq!(found, BETWEEN_DEVICES);
}

/// Kind 21 around a piece of a picture that disappears after a day, and around a reaction. Own devices show both.
#[test]
fn copies_of_a_brief_piece_and_a_reaction_keep_their_bytes() {
    let of = EventId([0xAB; 16]);
    let piece = Body::Piece {
        media: Media::Picture,
        of,
        part: 0,
        parts: 1,
        bytes: vec![7, 8],
    };
    let inner = [
        Body::Brief {
            life: Life::Day,
            body: Box::new(piece),
        },
        Body::About {
            of,
            what: About::Reaction("!".to_owned()),
        },
    ];
    let mut found = Vec::new();
    for body in inner {
        let event = Event {
            id: EventId([1; 16]),
            at: AT,
            lists: None,
            chain: None,
            body: Body::Between(Box::new(Between::OwnCopy {
                chat: [9; 33],
                body: Box::new(body),
            })),
        };
        let encoded = event.encode().unwrap();
        assert_eq!(Event::decode(&encoded), Ok(event));
        found.push(hex(&encoded).trim_end_matches('0').to_owned());
    }
    assert_eq!(found, OWN_COPIES);
}

/// For the chat `[9; 33]`: kind 16 (a day) around kind 9, piece 0 of 1 of the message `[0xAB; 16]`, bytes 7 and 8;
/// then kind 12, the reaction "!" to it.
const OWN_COPIES: [&str; 2] = [
    "0000005a01010101010101010101010101010101010000019b5a2c8d00150000000000000038\
     090909090909090909090909090909090909090909090909090909090909090909\
     100109abababababababababababababababab00010708",
    "0000005501010101010101010101010101010101010000019b5a2c8d00150000000000000033\
     090909090909090909090909090909090909090909090909090909090909090909\
     0cabababababababababababababababab21",
];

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
            chain: None,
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
        chain: None,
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
