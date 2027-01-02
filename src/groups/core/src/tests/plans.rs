// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! One copy for each member, and files that do not tell who belongs together (ADR-0056, T164).

use super::{Counter, key};
use crate::{FILE_SLOTS, file_plan, send_plan};
use alkanet_crypto_core::PublicKey;
use alloc::collections::BTreeSet;
use alloc::vec::Vec;

fn people(count: u8) -> Vec<PublicKey> {
    (1..=count).map(key).collect()
}

#[test]
fn each_member_gets_a_separate_copy() {
    let members = people(5);
    let copies = send_plan(&members, &key(3), b"hi");
    let to: Vec<_> = copies.iter().map(|copy| copy.to.clone()).collect();
    assert_eq!(
        to,
        [key(1), key(2), key(4), key(5)],
        "one for each member but the author"
    );
    assert!(copies.iter().all(|copy| copy.message == b"hi"));
    let twice = [key(1), key(2), key(1)];
    assert_eq!(
        send_plan(&twice, &key(9), b"hi").len(),
        2,
        "nobody gets two"
    );
}

#[test]
fn each_member_gets_a_separate_id_and_key_for_a_file() {
    let members = people(7);
    let slots = file_plan(&members, &mut Counter(5)).unwrap();
    let readers: Vec<_> = slots
        .iter()
        .filter_map(|slot| slot.reader.clone())
        .collect();
    let who: BTreeSet<_> = readers.iter().map(|(member, _)| member.clone()).collect();
    let keys: BTreeSet<_> = readers.iter().map(|(_, key)| key.0).collect();
    let ids: BTreeSet<_> = slots.iter().map(|slot| slot.id).collect();
    assert_eq!(who.into_iter().collect::<Vec<_>>(), members);
    assert_eq!((readers.len(), keys.len(), ids.len()), (7, 7, FILE_SLOTS));
    let too_many = people(21);
    assert!(file_plan(&too_many, &mut Counter(5)).is_none());
}

#[test]
fn unused_ids_hide_how_many_members_there_are() {
    let mut places = BTreeSet::new();
    for count in [1, 2, 10, 20] {
        for seed in 0..20 {
            let slots = file_plan(&people(count), &mut Counter(seed)).unwrap();
            assert_eq!(slots.len(), FILE_SLOTS, "always the same number of ids");
            let used = slots.iter().filter(|slot| slot.reader.is_some()).count();
            assert_eq!(used, usize::from(count));
            let first = slots.iter().position(|slot| slot.reader.is_some());
            places.insert(first);
        }
    }
    assert!(
        places.len() > 5,
        "real ids are mixed in at random places: {places:?}"
    );
}
