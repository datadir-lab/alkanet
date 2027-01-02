// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What is passed on, as bytes.

use alkanet_envelope_core::{About, Body, Event, EventId, FormatError, Life, Media};

const ID: EventId = EventId([7; 16]);

fn event(body: Body) -> Event {
    Event {
        id: ID,
        at: 5,
        lists: None,
        chain: None,
        body,
    }
}

fn text() -> Body {
    Body::Text("hi".to_owned())
}

fn piece() -> Body {
    Body::Piece {
        media: Media::Voice,
        of: ID,
        part: 0,
        parts: 1,
        bytes: vec![9],
    }
}

fn forwarded(body: Body) -> Body {
    Body::Forwarded(Box::new(body))
}

/// Committed bytes, after the ID and the time.
#[test]
fn what_is_forwarded_keeps_its_bytes() {
    let encoded = event(forwarded(text())).encode().unwrap();
    let expected = [18, 0, 0, 0, 0, 0, 0, 0, 3, 1, b'h', b'i'];
    assert!(encoded[4 + 1 + 16 + 8..].starts_with(&expected));
}

#[test]
fn texts_and_pieces_are_forwarded_and_can_disappear() {
    for body in [text(), piece()] {
        let brief = Body::Brief {
            life: Life::Day,
            body: Box::new(forwarded(body.clone())),
        };
        for body in [forwarded(body), brief] {
            let event = event(body);
            assert_eq!(Event::decode(&event.encode().unwrap()), Ok(event));
        }
    }
}

/// An answer would name a message of another chat, and what opens once must not be passed on.
#[test]
fn nothing_else_is_forwarded() {
    let answer = Body::About {
        of: ID,
        what: About::Reply("hi".to_owned()),
    };
    let once = Body::Once(Box::new(piece()));
    for body in [answer, once, forwarded(text()), Body::Timer(None)] {
        assert_eq!(event(forwarded(body)).encode(), Err(FormatError::Invalid));
    }
    let once = Body::Once(Box::new(forwarded(piece())));
    assert_eq!(event(once).encode(), Err(FormatError::Invalid));
    let good = event(forwarded(text())).encode().unwrap();
    for kind in (2..=255).filter(|kind| !matches!(kind, 9 | 10)) {
        let mut wrong = good.clone();
        wrong[4 + 1 + 16 + 8 + 1 + 4 + 4] = kind;
        assert_eq!(Event::decode(&wrong), Err(FormatError::Invalid), "{kind}");
    }
}
