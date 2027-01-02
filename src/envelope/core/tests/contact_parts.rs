// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A contact that one own device met travels to the others in parts when its account is too large for one event,
//! as accounts do. See the threat "a device of our own account or of a contact is added or shown by someone else".

use alkanet_crypto_core::sha256;
use alkanet_envelope_core::{
    AccountPart, Between, Body, Event, EventId, FormatError, Joining, Known, Lists,
    MAX_CONTACT_ACCOUNT, MAX_JOINED, MAX_JOINED_CONTACT, MAX_NAME, split,
};
use std::fmt::Write;

const OF: EventId = EventId([9; 16]);

fn bytes(length: usize) -> Vec<u8> {
    (0..length)
        .map(|index| u8::try_from(index % 251).expect("small"))
        .collect()
}

fn contact(name: usize, account: usize) -> Body {
    Body::Between(Box::new(Between::ContactAdded {
        chat: [3; 33],
        name: "n".repeat(name),
        account: bytes(account),
        met: 77,
    }))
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

/// The whole `whole` in `parts` parts, as a sender that checks neither kind nor length would send it.
fn forced_parts(whole: &[u8], parts: u8) -> Vec<AccountPart> {
    let hash = sha256(whole);
    let size = whole.len().div_ceil(usize::from(parts));
    whole
        .chunks(size)
        .zip(0..)
        .map(|(bytes, part)| AccountPart {
            of: OF,
            hash,
            part,
            parts,
            bytes: bytes.to_vec(),
        })
        .collect()
}

#[test]
fn a_contact_for_own_devices_is_split_and_joined() {
    let whole = contact(3, 140_000);
    let mut parts = split(&whole, OF).expect("it can be split");
    assert_eq!(parts.len(), 3);
    assert_eq!(join(parts.clone()), Ok(Some(whole.clone())));
    parts.reverse();
    assert_eq!(join(parts), Ok(Some(whole)));
}

#[test]
fn only_hellos_accounts_and_contacts_for_own_devices_are_split_either_way() {
    let others = [
        Body::Text("hi".to_owned()),
        Body::Between(Box::new(Between::Read {
            chat: [3; 33],
            ids: vec![OF],
        })),
        Body::Between(Box::new(Between::Forgotten {
            chat: [3; 33],
            at: 5,
        })),
    ];
    for body in others {
        assert_eq!(split(&body, OF), Err(FormatError::Invalid));
    }
    // A text, a copy for own devices and a read mark, each put into parts by hand.
    let read = [&[24][..], &[3; 33], &[9; 16]].concat();
    let copy = [&[21][..], &[3; 33], &[1], b"hi"].concat();
    for whole in [[&[1][..], b"hello"].concat(), copy, read] {
        assert_eq!(join(forced_parts(&whole, 2)), Err(FormatError::Invalid));
    }
}

#[test]
fn a_contact_takes_as_long_an_account_as_an_account_event() {
    let account = Body::Account(bytes(MAX_CONTACT_ACCOUNT));
    assert!(split(&account, OF).is_ok(), "the longest account in parts");
    let longer = Body::Account(bytes(MAX_CONTACT_ACCOUNT + 1));
    assert_eq!(split(&longer, OF), Err(FormatError::TooLarge));
    assert_eq!(MAX_CONTACT_ACCOUNT, MAX_JOINED - 1);

    let longest = contact(MAX_NAME, MAX_CONTACT_ACCOUNT);
    let parts = split(&longest, OF).expect("it can be split");
    assert_eq!(
        parts.iter().map(|part| part.bytes.len()).sum::<usize>(),
        MAX_JOINED_CONTACT
    );
    let mut reversed = parts.clone();
    reversed.reverse();
    assert_eq!(join(parts), Ok(Some(longest.clone())));
    assert_eq!(join(reversed), Ok(Some(longest)));

    let too_long = contact(MAX_NAME, MAX_CONTACT_ACCOUNT + 1);
    assert_eq!(split(&too_long, OF), Err(FormatError::TooLarge));
    let too_long_name = contact(MAX_NAME + 1, 10);
    assert_eq!(split(&too_long_name, OF), Err(FormatError::TooLarge));
}

#[test]
fn an_account_in_parts_is_still_no_longer_than_before() {
    // 600,000 bytes of a hello or an account, even though a contact for own devices may be a little longer.
    let whole = [&[5][..], &bytes(MAX_JOINED)].concat();
    assert_eq!(join(forced_parts(&whole, 10)), Err(FormatError::TooLarge));
    let longest = [&[5][..], &bytes(MAX_JOINED - 1)].concat();
    assert!(matches!(
        join(forced_parts(&longest, 10)),
        Ok(Some(Body::Account(_)))
    ));
}

fn event(body: Body) -> Event {
    let known = Known { term: 1, number: 1 };
    Event {
        id: EventId([7; 16]),
        at: 5,
        lists: Some(Lists {
            yours: known,
            mine: known,
        }),
        chain: None,
        body,
    }
}

#[test]
fn a_contact_that_fits_one_event_is_encoded_as_before() {
    // The largest account that this event took before it could travel in parts.
    let fits = event(contact(5, 16_384));
    let encoded = fits.encode().expect("it fits one event");
    assert_eq!(Event::decode(&encoded), Ok(fits));
    // SHA-256 of the same event, encoded before contacts could travel in parts.
    assert_eq!(hex(&sha256(&encoded)), BEFORE);
    let larger = event(contact(5, 60_000));
    assert!(
        larger.encode().is_ok(),
        "larger ones fit one event now, too"
    );
}

const BEFORE: &str = "01c03f2570a8fd297701eb304873105d2a2146fa5de4d10aa1133b9db4953c8e";

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}
