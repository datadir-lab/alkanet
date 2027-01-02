// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The bytes of a member list have one form (ADR-0064). The fuzz target `members` tries the rest.

use super::{Plain, group, remove};
use crate::{FormatError, Role, decode_list, encode_list};

#[test]
fn a_member_list_reads_back_to_the_same_changes() {
    let (mut list, changes) = group(&[(2, Role::Owner), (3, Role::Owner)]);
    list.receive(remove(&[1, 2], 3, 40, changes.last().unwrap()), &Plain)
        .unwrap();
    let bytes = list.encode().unwrap();
    let decoded = decode_list(&bytes).unwrap();
    assert_eq!(decoded, list.changes());
    assert_eq!(encode_list(&decoded).unwrap(), bytes);
    assert_eq!(bytes[0], 1, "the version comes first");
}

#[test]
fn damaged_lists_are_refused() {
    let (list, _) = group(&[(2, Role::Member)]);
    let bytes = list.encode().unwrap();
    for end in 0..bytes.len() {
        assert!(decode_list(&bytes[..end]).is_err());
    }
    let longer = [&bytes[..], &[0]].concat();
    assert_eq!(decode_list(&longer), Err(FormatError::Length));
    let mut newer = bytes.clone();
    newer[0] = 2;
    assert_eq!(decode_list(&newer), Err(FormatError::Version));
}

#[test]
fn a_change_has_one_form() {
    let (_, changes) = group(&[(2, Role::Owner), (3, Role::Owner)]);
    let change = remove(&[1, 2], 3, 40, changes.last().unwrap());
    assert!(encode_list(core::slice::from_ref(&change)).is_ok());
    let mut twice = change.clone();
    twice.signatures.push(twice.signatures[1].clone());
    assert_eq!(encode_list(&[twice]), Err(FormatError::Invalid));
    let mut unordered = change.clone();
    unordered.parents.push(unordered.parents[0].clone());
    assert_eq!(encode_list(&[unordered]), Err(FormatError::Invalid));
    let mut empty_key = change;
    empty_key.kind = crate::Kind::Remove {
        who: alkanet_crypto_core::PublicKey(alloc::vec![]),
    };
    assert_eq!(encode_list(&[empty_key]), Err(FormatError::Invalid));
}
