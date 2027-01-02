// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What disappears, as bytes.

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

fn brief(body: Body) -> Body {
    Body::Brief {
        life: Life::Week,
        body: Box::new(body),
    }
}

/// Committed bytes, after the ID and the time.
#[test]
fn timers_and_brief_messages_keep_their_bytes() {
    let week = vec![15, 0, 0, 0, 0, 0, 0, 0, 1, 2];
    let hi = vec![16, 0, 0, 0, 0, 0, 0, 0, 4, 2, 1, b'h', b'i'];
    let text = brief(Body::Text("hi".to_owned()));
    for (body, bytes) in [(Body::Timer(Some(Life::Week)), week), (text, hi)] {
        let encoded = event(body).encode().unwrap();
        assert!(encoded[4 + 1 + 16 + 8..].starts_with(&bytes));
    }
}

#[test]
fn everything_in_a_chat_can_disappear() {
    let what = About::Reply("yes".to_owned());
    let piece = Body::Piece {
        media: Media::Voice,
        of: ID,
        part: 0,
        parts: 1,
        bytes: vec![1],
    };
    let bodies = [
        Body::Text("hi".to_owned()),
        Body::About { of: ID, what },
        piece,
    ];
    let timers = [None, Some(Life::Day)].map(Body::Timer);
    for body in bodies.map(brief).into_iter().chain(timers) {
        let event = event(body);
        assert_eq!(Event::decode(&event.encode().unwrap()), Ok(event));
    }
}

/// Otherwise one message could hide many others, or make a device run out of memory.
#[test]
fn nothing_else_fits_inside() {
    let inside = brief(Body::Text("hi".to_owned()));
    let what = About::TakenBack;
    for body in [inside, Body::Timer(None), Body::About { of: ID, what }] {
        assert_eq!(event(brief(body)).encode(), Err(FormatError::Invalid));
    }
    let good = event(brief(Body::Text("hi".to_owned()))).encode().unwrap();
    let start = 4 + 1 + 16 + 8 + 1 + 4 + 4;
    // An unknown time, no time, and every kind that does not belong there.
    let bad = [(0, 9), (0, 0)].into_iter();
    let kinds = [0, 2, 4, 5, 6, 7, 8, 12, 13, 14, 15, 16, 17, 18, 19, 255];
    for (at, value) in bad.chain(kinds.map(|kind| (1, kind))) {
        let mut wrong = good.clone();
        wrong[start + at] = value;
        assert_eq!(
            Event::decode(&wrong),
            Err(FormatError::Invalid),
            "{at} {value}"
        );
    }
}
