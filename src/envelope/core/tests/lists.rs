// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Every event names the device lists that its author knows, so that a relay cannot hide a newer one by
//! dropping the messages that carry it. See the spec about several devices, section 3.

use alkanet_envelope_core::{Body, Event, EventId, FormatError, Known, Lists};

fn event(lists: Option<Lists>) -> Event {
    Event {
        id: EventId([1; 16]),
        at: 5,
        lists,
        chain: None,
        body: Body::Text("hi".to_owned()),
    }
}

const LISTS: Lists = Lists {
    yours: Known { term: 1, number: 2 },
    mine: Known { term: 3, number: 4 },
};

#[test]
fn the_known_lists_survive_the_way() {
    let encoded = event(Some(LISTS)).encode().unwrap();
    assert_eq!(Event::decode(&encoded), Ok(event(Some(LISTS))));
}

#[test]
fn an_event_without_lists_is_still_version_1() {
    let encoded = event(None).encode().unwrap();
    assert_eq!(encoded[4], 1);
    assert_eq!(Event::decode(&encoded), Ok(event(None)));
}

#[test]
fn the_lists_cost_32_bytes_and_no_larger_padding_for_a_short_text() {
    let without = event(None).encode().unwrap();
    let with = event(Some(LISTS)).encode().unwrap();
    assert_eq!(with[4], 2);
    assert_eq!(with.len(), without.len());
    let length = |bytes: &[u8]| u32::from_be_bytes(bytes[..4].try_into().unwrap());
    assert_eq!(length(&with), length(&without) + 32);
}

#[test]
fn the_highest_numbers_are_read_as_they_are() {
    let far = Known {
        term: u64::MAX,
        number: u64::MAX,
    };
    let lists = Lists {
        yours: far,
        mine: far,
    };
    let encoded = event(Some(lists)).encode().unwrap();
    assert_eq!(Event::decode(&encoded).unwrap().lists, Some(lists));
}

#[test]
fn a_newer_term_is_newer_whatever_the_number() {
    let old = Known {
        term: 1,
        number: 900,
    };
    assert!(Known { term: 2, number: 1 } > old);
    assert!(
        Known {
            term: 1,
            number: 901
        } > old
    );
}

/// Version 3 adds a chain (ADR-0072), so the first unknown version is 4.
#[test]
fn an_unknown_version_is_refused() {
    let mut encoded = event(Some(LISTS)).encode().unwrap();
    encoded[4] = 4;
    assert_eq!(Event::decode(&encoded), Err(FormatError::UnknownVersion(4)));
}
