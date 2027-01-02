// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

use super::{Body, Event, EventId, MAX_PARTS, MAX_PIECE, MAX_TEXT, Media};
use crate::about::About;
use crate::{Address, FormatError, Writer, padding};
use alloc::{string::ToString, vec::Vec};

fn event(body: Body) -> Event {
    Event {
        id: EventId([1; 16]),
        at: 1_766_700_000_000,
        lists: None,
        chain: None,
        body,
    }
}

fn picture(part: u8, parts: u8, length: usize) -> Body {
    Body::Piece {
        media: Media::Picture,
        of: EventId([8; 16]),
        part,
        parts,
        bytes: [9].repeat(length),
    }
}

fn about(what: About) -> Body {
    let of = EventId([9; 16]);
    Body::About { of, what }
}

/// An event as another version could write it.
fn with_fallback(version: u8, kind: u8, fallback: &str, content: &[u8]) -> Vec<u8> {
    let event = Writer::new()
        .byte(version)
        .fixed(&[1; 16])
        .number(5)
        .byte(kind);
    padding::pad(&event.sized(fallback.as_bytes()).sized(content).finish(), 0).unwrap()
}

fn raw(version: u8, kind: u8, content: &[u8]) -> Vec<u8> {
    with_fallback(version, kind, "", content)
}

#[test]
fn every_kind_survives_a_round_trip() {
    for body in [
        Body::Text("Ahoj, čo robíš? 🌿".to_string()),
        Body::Text(alloc::string::String::new()),
        Body::Text("x".repeat(MAX_TEXT)),
        Body::Delivered([EventId([2; 16])].to_vec()),
        Body::Delivered([EventId([2; 16]), EventId([3; 16])].to_vec()),
        Body::Hello {
            name: "Ana".to_string(),
            relay: "relay.example:4600".to_string(),
            reply_to: Address([3; 32]),
            account: [4; 300].to_vec(),
        },
        Body::Account([5; 300].to_vec()),
        about(About::Reply("x".repeat(MAX_TEXT))),
        about(About::Reaction("🌿".to_string())),
        about(About::Reaction(alloc::string::String::new())),
        about(About::Change("later".to_string())),
        about(About::TakenBack),
        Body::Name("Ana".to_string()),
        Body::Name(alloc::string::String::new()),
        Body::Suggest {
            number: [6; 16],
            name: "Ben".to_string(),
            invite: "alkanet:".to_string(),
        },
        Body::Agree {
            number: [7; 16],
            invite: "alkanet:".to_string(),
        },
        picture(0, 1, 1),
        picture(MAX_PARTS - 1, MAX_PARTS, MAX_PIECE),
        Body::Call([1; 81].to_vec()),
    ] {
        let event = event(body);
        assert_eq!(Event::decode(&event.encode().unwrap()), Ok(event));
    }
}

#[test]
fn short_texts_have_the_same_length() {
    let length = |text: &str| event(Body::Text(text.to_string())).encode().unwrap().len();
    assert_eq!(
        length("yes"),
        length("I will be there at eight, bring the banner")
    );
}

#[test]
fn shows_the_fallback_of_unknown_kinds() {
    let fallback = "a poll".to_string();
    let decoded = Event::decode(&with_fallback(1, 200, "a poll", b"anything")).unwrap();
    assert_eq!(decoded.body, Body::Unknown { fallback });
    assert_eq!(decoded.encode(), Err(FormatError::Invalid));
}

#[test]
fn rejects_what_it_should() {
    let hidden_fallback = with_fallback(1, 1, "hidden", b"hi");
    let named = [&[0; 19][..], &[1, b'a', 0, 0, 0, 0]].concat();
    for (bytes, error) in [
        (raw(4, 1, b"hi"), FormatError::UnknownVersion(4)),
        (raw(1, 1, &[0xFF]), FormatError::Invalid),
        (hidden_fallback, FormatError::Invalid),
        (raw(1, 2, &[0; 15]), FormatError::WrongLength),
        (raw(1, 2, &[0; 17]), FormatError::WrongLength),
        (raw(1, 4, &[0; 43]), FormatError::WrongLength),
        (raw(1, 6, &[0xFF]), FormatError::Invalid),
        (raw(1, 6, &[b'a'; 401]), FormatError::TooLarge),
        (raw(1, 7, &[0; 23]), FormatError::WrongLength),
        (raw(1, 8, &named), FormatError::Invalid),
    ] {
        assert_eq!(Event::decode(&bytes), Err(error));
    }
    let long = event(Body::Text("x".repeat(MAX_TEXT + 1)));
    assert_eq!(long.encode(), Err(FormatError::TooLarge));
}

#[test]
fn pieces_of_pictures_have_to_make_sense() {
    for (part, parts, length) in [
        (0, 0, 1),
        (1, 1, 1),
        (0, MAX_PARTS + 1, 1),
        (0, 1, 0),
        (0, 1, MAX_PIECE + 1),
    ] {
        assert!(event(picture(part, parts, length)).encode().is_err());
        let content = [&[8; 16][..], &[part, parts], &[9].repeat(length)].concat();
        assert!(Event::decode(&raw(1, 9, &content)).is_err());
    }
}

#[test]
fn what_is_said_about_a_message_has_limits() {
    for (kind, content) in [
        (12, [7; 16 + 33].as_slice()),
        (14, &[7; 17]),
        (11, &[7; 15]),
    ] {
        assert!(Event::decode(&raw(1, kind, content)).is_err(), "{kind}");
    }
    let long = about(About::Reaction("x".repeat(33)));
    let event = Event {
        id: EventId([1; 16]),
        at: 5,
        lists: None,
        chain: None,
        body: long,
    };
    assert_eq!(event.encode(), Err(FormatError::TooLarge));
}

#[test]
fn a_call_message_is_short_and_never_empty() {
    assert!(event(Body::Call([1; 128].to_vec())).encode().is_ok());
    let long = event(Body::Call([1; 129].to_vec())).encode();
    assert_eq!(long, Err(FormatError::TooLarge));
    let empty = event(Body::Call(alloc::vec::Vec::new())).encode();
    assert_eq!(empty, Err(FormatError::Invalid));
}

#[test]
fn a_call_message_looks_like_a_short_text_to_a_relay() {
    let offer = event(Body::Call([1; 81].to_vec()))
        .encode()
        .expect("it encodes");
    let text = event(Body::Text("See you at the gate".into())).encode();
    assert_eq!(offer.len(), text.expect("it encodes").len());
    assert_eq!(
        Event::decode(&offer).map(|event| event.body),
        Ok(Body::Call([1; 81].to_vec()))
    );
}
