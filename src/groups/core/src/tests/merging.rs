// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Changes made during a split merge the same way on every client, in every order (ADR-0056, T162).

use super::{Plain, agree, change, group, invite, key, remove};
use crate::{Change, Kind, MemberList, Role};
use alloc::vec::Vec;

/// Every order of `items`.
fn orders<T: Clone>(items: &[T]) -> Vec<Vec<T>> {
    if items.len() <= 1 {
        return alloc::vec![items.to_vec()];
    }
    let mut all = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let mut rest = items.to_vec();
        rest.remove(index);
        for mut order in orders(&rest) {
            order.insert(0, item.clone());
            all.push(order);
        }
    }
    all
}

/// Gives the changes to a copy of the list in this order, and what the list then says.
fn arrive(list: &MemberList, changes: &[Change]) -> (Vec<u8>, MemberList) {
    let mut list = list.clone();
    for change in changes {
        list.receive(change.clone(), &Plain).unwrap();
    }
    (list.encode().unwrap(), list)
}

#[test]
fn removal_wins_after_a_split() {
    let people = [
        (2, Role::Owner),
        (3, Role::Owner),
        (4, Role::Owner),
        (5, Role::Member),
    ];
    let (list, changes) = group(&people);
    let split = changes.last().unwrap();
    // One side: owners 1 and 2 remove owner 3, then owner 1 invites 7, who agrees.
    let out_3 = remove(&[1, 2], 3, 60, split);
    let asks_7 = invite(1, 7, Role::Member, 61, &out_3);
    let joins_7 = agree(7, 62, &asks_7);
    // The other side: owner 3 invites 6, who agrees, then owners 3 and 4 remove owner 1.
    let asks_6 = invite(3, 6, Role::Member, 70, split);
    let joins_6 = agree(6, 71, &asks_6);
    let out_1 = remove(&[3, 4], 1, 72, &joins_6);
    let split_changes = [out_3, asks_7, joins_7, asks_6, joins_6, out_1];

    let mut results = orders(&split_changes)
        .into_iter()
        .map(|order| arrive(&list, &order));
    let (bytes, first) = results.next().unwrap();
    let members: Vec<_> = first.members().keys().cloned().collect();
    assert_eq!(
        members,
        [key(2), key(4), key(5)],
        "both removed owners leave, and their additions do not count"
    );
    for (other, list) in results {
        assert!(
            other == bytes && list.heads() == first.heads(),
            "an order merged differently"
        );
    }
}

#[test]
fn a_change_after_the_merge_sees_the_merged_members() {
    let people = [(2, Role::Owner), (3, Role::Owner), (4, Role::Member)];
    let (mut list, changes) = group(&people);
    let split = changes.last().unwrap();
    let out_4 = remove(&[1], 4, 60, split);
    let asks_5 = invite(2, 5, Role::Member, 70, split);
    for change in [out_4.clone(), asks_5.clone()] {
        list.receive(change, &Plain).unwrap();
    }
    assert_eq!(list.heads().len(), 2);
    let joins_5 = agree(5, 71, &asks_5);
    let by_4 = change(4, &[], 80, &[&out_4, &asks_5], Kind::Leave);
    list.receive(joins_5, &Plain).unwrap();
    assert!(
        list.receive(by_4, &Plain).is_err(),
        "a removed member cannot act after the merge"
    );
    let members: Vec<_> = list.members().keys().cloned().collect();
    assert_eq!(members, [key(1), key(2), key(3), key(5)]);
}

#[test]
fn two_versions_of_one_change_resolve_to_the_same_one() {
    let (list, changes) = group(&[(2, Role::Member)]);
    let after = changes.last().unwrap();
    let one = invite(1, 3, Role::Member, 50, after);
    let other = invite(1, 4, Role::Admin, 50, after);
    let (a, _) = arrive(&list, &[one.clone(), other.clone()]);
    let (b, _) = arrive(&list, &[other, one]);
    assert_eq!(a, b);
}

#[test]
fn a_change_waits_for_the_changes_it_follows() {
    let (list, changes) = group(&[]);
    let asked = invite(1, 2, Role::Member, 20, changes.last().unwrap());
    let joined = agree(2, 21, &asked);
    let mut list = list;
    assert_eq!(list.receive(joined, &Plain), Ok(crate::Received::Waiting));
    assert!(list.role(&key(2)).is_none());
    list.receive(asked, &Plain).unwrap();
    assert_eq!(list.role(&key(2)), Some(Role::Member));
}
