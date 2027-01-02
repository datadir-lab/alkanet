// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Every event with lists also says where it stands in its author's chain, so that a copied device that writes is
//! noticed (ADR-0072).

use alkanet_envelope_core::{
    Body, Chain, Event, EventId, FIRST, FormatError, Known, LABEL, Lists, MAX_PIECE, MAX_TEXT,
    Media, unpadded,
};

const LISTS: Lists = Lists {
    yours: Known { term: 1, number: 2 },
    mine: Known { term: 3, number: 4 },
};

const CHAIN: Chain = Chain {
    number: 7,
    previous: [0xEE; 32],
};

fn event(lists: Option<Lists>, chain: Option<Chain>, body: Body) -> Event {
    Event {
        id: EventId([1; 16]),
        at: 5,
        lists,
        chain,
        body,
    }
}

fn text(chain: Option<Chain>) -> Event {
    event(Some(LISTS), chain, Body::Text("hi".to_owned()))
}

#[test]
fn the_chain_survives_the_way() {
    let encoded = text(Some(CHAIN)).encode().unwrap();
    assert_eq!(encoded[4], 3);
    assert_eq!(Event::decode(&encoded), Ok(text(Some(CHAIN))));
}

#[test]
fn versions_1_and_2_are_still_read() {
    for (version, event) in [
        (1, event(None, None, Body::Name("A".to_owned()))),
        (2, text(None)),
    ] {
        let encoded = event.encode().unwrap();
        assert_eq!(encoded[4], version);
        assert_eq!(Event::decode(&encoded), Ok(event));
    }
}

#[test]
fn the_chain_costs_40_bytes() {
    let length = |bytes: &[u8]| u32::from_be_bytes(bytes[..4].try_into().unwrap());
    let without = text(None).encode().unwrap();
    let with = text(Some(CHAIN)).encode().unwrap();
    assert_eq!(length(&with), length(&without) + 40);
    assert_eq!(with.len(), without.len());
}

/// A chain says something about the reader's account, which only events with lists name.
#[test]
fn a_chain_without_lists_is_not_written() {
    let lonely = event(None, Some(CHAIN), Body::Text("hi".to_owned()));
    assert_eq!(lonely.encode(), Err(FormatError::Invalid));
}

#[test]
fn the_largest_events_still_fit_with_a_chain() {
    let largest = [
        Body::Text("a".repeat(MAX_TEXT)),
        Body::Piece {
            media: Media::Picture,
            of: EventId([2; 16]),
            part: 0,
            parts: 1,
            bytes: vec![9; MAX_PIECE],
        },
        Body::Piece {
            media: Media::Voice,
            of: EventId([2; 16]),
            part: 0,
            parts: 1,
            bytes: vec![9; MAX_PIECE],
        },
    ];
    let far = Chain {
        number: u64::MAX,
        previous: [0xFF; 32],
    };
    for body in largest {
        let without = event(Some(LISTS), None, body.clone()).encode().unwrap();
        let with = event(Some(LISTS), Some(far), body).encode().unwrap();
        assert_eq!(with.len(), without.len(), "the same padding class");
    }
}

#[test]
fn the_hash_covers_the_event_without_its_padding() {
    let encoded = text(Some(CHAIN)).encode().unwrap();
    let bytes = unpadded(&encoded).unwrap();
    assert_eq!(
        bytes.len(),
        encoded.len() - encoded.iter().rev().take_while(|b| **b == 0).count() - 4
    );
    assert_eq!(bytes[0], 3);
    assert_eq!(unpadded(&encoded[1..]), Err(FormatError::WrongLength));
    assert_eq!(FIRST, [0; 32]);
    assert_eq!(LABEL, b"alkanet event chain 1");
}
