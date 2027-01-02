// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Updates, kind 27, and what older versions make of them. See ADR-0066.

use alkanet_envelope_core::{Body, Event, EventId, FormatError, Life, Media};

const AT: u64 = 0x0000_019B_5A2C_8D00;

fn event(body: Body) -> Event {
    Event {
        id: EventId([7; 16]),
        at: AT,
        lists: None,
        chain: None,
        body,
    }
}

fn update(body: Body) -> Body {
    Body::Update(Box::new(body))
}

fn piece() -> Body {
    Body::Piece {
        media: Media::Picture,
        of: EventId([8; 16]),
        part: 0,
        parts: 1,
        bytes: vec![5; 3],
    }
}

/// Without padding: kind, the empty fallback, then the kind inside and its content.
#[test]
fn a_text_update_keeps_its_bytes() {
    let encoded = event(update(Body::Text("hi".to_owned()))).encode().unwrap();
    let start = 4 + 1 + 16 + 8;
    let expected = [&[27][..], &[0, 0, 0, 0], &[0, 0, 0, 3], &[1], b"hi"].concat();
    assert_eq!(&encoded[start..start + expected.len()], expected.as_slice());
}

#[test]
fn texts_and_pieces_of_pictures_can_be_updates() {
    for body in [Body::Text("the garden in May".to_owned()), piece()] {
        let encoded = event(update(body.clone())).encode().unwrap();
        assert_eq!(Event::decode(&encoded).unwrap().body, update(body));
    }
}

/// An update cannot also disappear later, open once, be forwarded, answer or be inside another update.
#[test]
fn nothing_else_can_be_an_update() {
    let text = || Box::new(Body::Text("hi".to_owned()));
    let others = [
        Body::Once(Box::new(piece())),
        Body::Forwarded(text()),
        Body::Brief {
            life: Life::Day,
            body: text(),
        },
        update(Body::Text("hi".to_owned())),
        Body::Piece {
            media: Media::Voice,
            of: EventId([8; 16]),
            part: 0,
            parts: 1,
            bytes: vec![5; 3],
        },
        Body::Name("Ana".to_owned()),
    ];
    for other in others {
        assert_eq!(event(update(other)).encode(), Err(FormatError::Invalid));
    }
    let brief = Body::Brief {
        life: Life::Day,
        body: Box::new(update(Body::Text("hi".to_owned()))),
    };
    let forwarded = Body::Forwarded(Box::new(update(Body::Text("hi".to_owned()))));
    for wrapped in [brief, forwarded] {
        assert_eq!(event(wrapped).encode(), Err(FormatError::Invalid));
    }
}

/// Forged bytes with another kind inside are refused, not shown.
#[test]
fn an_update_with_another_kind_inside_is_refused() {
    let encoded = event(update(Body::Text("hi".to_owned()))).encode().unwrap();
    let inner = 4 + 1 + 16 + 8 + 1 + 4 + 4;
    for kind in [6, 16, 17, 18, 19, 20, 21, 22, 23, 27, 99] {
        let mut forged = encoded.clone();
        forged[inner] = kind;
        assert!(Event::decode(&forged).is_err(), "kind {kind}");
    }
}

/// An older version, which does not know kind 27, sees an event from a newer one with an empty fallback,
/// which it ignores (ADR-0045 has the same rule for kind 16).
#[test]
fn an_older_version_sees_an_update_as_unknown_with_nothing_to_show() {
    let encoded = event(update(Body::Text("hi".to_owned()))).encode().unwrap();
    let start = 4 + 1 + 16 + 8;
    let mut older = encoded;
    // What an older version knows: kind 29 stands for any kind it has never heard of.
    older[start] = 29;
    let body = Event::decode(&older).unwrap().body;
    assert_eq!(
        body,
        Body::Unknown {
            fallback: String::new()
        }
    );
}
