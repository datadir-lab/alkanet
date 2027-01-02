// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What can be opened once, as bytes.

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

fn piece(media: Media) -> Body {
    Body::Piece {
        media,
        of: ID,
        part: 0,
        parts: 1,
        bytes: vec![9],
    }
}

fn once(body: Body) -> Body {
    Body::Once(Box::new(body))
}

/// Committed bytes, after the ID and the time.
#[test]
fn what_opens_once_keeps_its_bytes() {
    let encoded = event(once(piece(Media::Picture))).encode().unwrap();
    let start = [17, 0, 0, 0, 0, 0, 0, 0, 20, 9];
    let expected = [&start[..], &[7; 16], &[0, 1, 9]].concat();
    assert!(encoded[4 + 1 + 16 + 8..].starts_with(&expected));
}

#[test]
fn it_can_also_disappear() {
    for media in [Media::Picture, Media::Voice] {
        let brief = Body::Brief {
            life: Life::Day,
            body: Box::new(once(piece(media))),
        };
        for body in [once(piece(media)), brief] {
            let event = event(body);
            assert_eq!(Event::decode(&event.encode().unwrap()), Ok(event));
        }
    }
}

/// Otherwise a text could pretend to be a picture, or one message could hide many others.
#[test]
fn only_pieces_open_once() {
    let text = Body::Text("hi".to_owned());
    let brief = Body::Brief {
        life: Life::Day,
        body: Box::new(piece(Media::Picture)),
    };
    let what = About::Reply("hi".to_owned());
    let others = [
        text,
        brief,
        once(piece(Media::Voice)),
        Body::About { of: ID, what },
    ];
    for body in others {
        assert_eq!(event(once(body)).encode(), Err(FormatError::Invalid));
    }
    let good = event(once(piece(Media::Picture))).encode().unwrap();
    for kind in (0..=255).filter(|kind| !matches!(kind, 9 | 10)) {
        let mut wrong = good.clone();
        wrong[4 + 1 + 16 + 8 + 1 + 4 + 4] = kind;
        assert_eq!(Event::decode(&wrong), Err(FormatError::Invalid), "{kind}");
    }
}
