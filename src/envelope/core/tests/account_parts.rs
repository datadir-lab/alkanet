// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Accounts too large for one event travel in parts, and a hostile sender cannot use the parts against the
//! reader. See the threat "a contact fills memory or mixes accounts with parts of a proof".

use alkanet_envelope_core::{
    AccountPart, Address, Body, Chain, Event, EventId, FIRST, FormatError, Joining, Known, Life,
    Lists, MAX_ACCOUNT_PART, MAX_JOINED, split,
};

const OF: EventId = EventId([9; 16]);

fn event(body: Body) -> Event {
    let known = Known { term: 1, number: 1 };
    Event {
        id: EventId([7; 16]),
        at: 5,
        lists: Some(Lists {
            yours: known,
            mine: known,
        }),
        // Events to contacts are numbered (ADR-0072), which makes the start of the event longest.
        chain: Some(Chain {
            number: 1,
            previous: FIRST,
        }),
        body,
    }
}

fn account(length: usize) -> Body {
    Body::Account(
        (0..length)
            .map(|index| u8::try_from(index % 251).expect("small"))
            .collect(),
    )
}

fn parts(body: &Body) -> Vec<AccountPart> {
    split(body, OF).expect("it can be split")
}

/// Adds the parts in this order and returns what the last one gave.
fn join(parts: Vec<AccountPart>) -> Result<Option<Body>, FormatError> {
    let mut joining = Joining::new(&parts[0]);
    let mut last = None;
    for part in parts {
        last = joining.add(part)?;
    }
    Ok(last)
}

#[test]
fn an_account_that_fits_one_event_is_not_split() {
    let fits = event(account(65_426));
    assert!(fits.encode().is_ok());
    assert_eq!(event(account(65_427)).encode(), Err(FormatError::TooLarge));
}

#[test]
fn a_large_account_survives_in_parts_in_any_order() {
    let whole = account(150_000);
    let sent = parts(&whole);
    assert_eq!(sent.len(), 3);
    for part in &sent {
        let encoded = event(Body::AccountPart(part.clone())).encode().unwrap();
        assert_eq!(encoded.len(), 65_536, "a relay sees only large envelopes");
        let decoded = Event::decode(&encoded).unwrap();
        assert_eq!(decoded.body, Body::AccountPart(part.clone()));
    }
    assert_eq!(join(sent.clone()), Ok(Some(whole.clone())));
    let reversed = sent.into_iter().rev().collect();
    assert_eq!(join(reversed), Ok(Some(whole)));
}

#[test]
fn a_hello_survives_in_parts() {
    let hello = Body::Hello {
        name: "Ana".to_owned(),
        relay: "relay".to_owned(),
        reply_to: Address([3; 32]),
        account: vec![5; 100_000],
    };
    assert_eq!(join(parts(&hello)), Ok(Some(hello)));
}

#[test]
fn the_largest_part_fits_one_event_with_lists() {
    let sent = parts(&account(2 * MAX_ACCOUNT_PART));
    assert!(sent.iter().all(|part| part.bytes.len() <= MAX_ACCOUNT_PART));
    for part in sent {
        assert!(event(Body::AccountPart(part)).encode().is_ok());
    }
}

#[test]
fn only_accounts_and_hellos_are_split_and_never_too_much() {
    assert_eq!(
        split(&Body::Text("hi".to_owned()), OF),
        Err(FormatError::Invalid)
    );
    assert_eq!(split(&account(MAX_JOINED), OF), Err(FormatError::TooLarge));
    assert!(split(&account(MAX_JOINED - 1), OF).is_ok());
}

#[test]
fn a_part_that_contradicts_an_earlier_one_drops_the_whole() {
    let sent = parts(&account(150_000));
    let other_hash = AccountPart {
        hash: [1; 32],
        ..sent[1].clone()
    };
    let other_count = AccountPart {
        parts: 4,
        ..sent[1].clone()
    };
    let other_bytes = AccountPart {
        bytes: vec![1; 10],
        ..sent[0].clone()
    };
    for hostile in [other_hash, other_count, other_bytes] {
        let mut joining = Joining::new(&sent[0]);
        assert_eq!(joining.add(sent[0].clone()), Ok(None));
        assert_eq!(joining.add(hostile), Err(FormatError::Invalid));
    }
}

#[test]
fn the_same_part_twice_is_harmless() {
    let sent = parts(&account(150_000));
    let mut joining = Joining::new(&sent[0]);
    assert_eq!(joining.add(sent[0].clone()), Ok(None));
    assert_eq!(joining.add(sent[0].clone()), Ok(None));
}

#[test]
fn a_whole_whose_hash_does_not_match_is_dropped() {
    let mut sent = parts(&account(150_000));
    sent[2].bytes[0] ^= 1;
    assert_eq!(join(sent), Err(FormatError::Invalid));
}

#[test]
fn a_whole_that_is_too_long_is_dropped_before_it_is_complete() {
    let hash = [0; 32];
    let part = |part| AccountPart {
        of: OF,
        hash,
        part,
        parts: 10,
        bytes: vec![5; MAX_ACCOUNT_PART],
    };
    let mut joining = Joining::new(&part(0));
    for number in 0..9 {
        assert_eq!(joining.add(part(number)), Ok(None));
    }
    assert_eq!(joining.add(part(9)), Err(FormatError::TooLarge));
}

#[test]
fn a_whole_of_another_kind_is_dropped() {
    let text = [&[1_u8][..], b"hi"].concat();
    let hash = hash_of(&text);
    let sent = vec![
        AccountPart {
            of: OF,
            hash,
            part: 0,
            parts: 2,
            bytes: text[..1].to_vec(),
        },
        AccountPart {
            of: OF,
            hash,
            part: 1,
            parts: 2,
            bytes: text[1..].to_vec(),
        },
    ];
    assert_eq!(join(sent), Err(FormatError::Invalid));
}

#[test]
fn parts_out_of_range_do_not_decode() {
    let good = parts(&account(150_000))[0].clone();
    let bad = [
        AccountPart {
            parts: 1,
            part: 0,
            ..good.clone()
        },
        AccountPart {
            parts: 11,
            ..good.clone()
        },
        AccountPart {
            part: 3,
            ..good.clone()
        },
        AccountPart {
            bytes: Vec::new(),
            ..good.clone()
        },
        AccountPart {
            bytes: vec![0; MAX_ACCOUNT_PART + 1],
            ..good
        },
    ];
    for part in bad {
        assert!(event(Body::AccountPart(part)).encode().is_err());
    }
}

#[test]
fn a_part_is_never_inside_another_event() {
    let part = parts(&account(150_000))[0].clone();
    let inside = [
        Body::Brief {
            life: Life::Day,
            body: Box::new(Body::AccountPart(part.clone())),
        },
        Body::Once(Box::new(Body::AccountPart(part.clone()))),
        Body::Forwarded(Box::new(Body::AccountPart(part))),
    ];
    for body in inside {
        assert_eq!(event(body).encode(), Err(FormatError::Invalid));
    }
}

#[test]
fn older_versions_ignore_parts_silently() {
    let part = parts(&account(150_000))[0].clone();
    let encoded = event(Body::AccountPart(part)).encode().unwrap();
    // Version, ID, time, lists, chain, kind: then the fallback, which is empty.
    let start = 4 + 1 + 16 + 8 + 32 + 40;
    assert_eq!(encoded[start], 28);
    assert_eq!(encoded[start + 1..start + 5], [0; 4]);
    // An older version reads a kind it does not know, with an empty fallback, as nothing to show.
    let mut unknown = encoded;
    unknown[start] = 250;
    let decoded = Event::decode(&unknown).unwrap();
    assert_eq!(
        decoded.body,
        Body::Unknown {
            fallback: String::new()
        }
    );
}

fn hash_of(bytes: &[u8]) -> [u8; 32] {
    alkanet_crypto_core::sha256(bytes)
}
