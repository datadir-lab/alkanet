// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The picture of the author, as bytes. See ADR-0062.

use alkanet_envelope_core::{Body, Event, EventId, FormatError, Life, MAX_PORTRAIT};

fn event(body: Body) -> Event {
    Event {
        id: EventId([7; 16]),
        at: 5,
        lists: None,
        chain: None,
        body,
    }
}

fn portrait(length: usize) -> Body {
    Body::Portrait([0xff, 0xd8, 0xff].repeat(length.div_ceil(3))[..length].to_vec())
}

#[test]
fn a_picture_of_the_author_survives_and_always_fills_the_largest_size() {
    for length in [0, 3, MAX_PORTRAIT] {
        let encoded = event(portrait(length)).encode().unwrap();
        assert_eq!(encoded.len(), 65_536, "a relay sees one large envelope");
        assert_eq!(Event::decode(&encoded), Ok(event(portrait(length))));
    }
}

#[test]
fn a_picture_of_the_author_has_a_limit() {
    let too_large = event(portrait(MAX_PORTRAIT + 1)).encode();
    assert_eq!(too_large, Err(FormatError::TooLarge));
}

#[test]
fn a_picture_of_the_author_is_never_inside_another_event() {
    let inside = [
        Body::Brief {
            life: Life::Day,
            body: Box::new(portrait(3)),
        },
        Body::Once(Box::new(portrait(3))),
        Body::Forwarded(Box::new(portrait(3))),
    ];
    for body in inside {
        assert_eq!(event(body).encode(), Err(FormatError::Invalid));
    }
}
