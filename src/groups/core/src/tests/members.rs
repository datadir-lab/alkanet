// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Who may change the members, and how (ADR-0056, T161, T163).

use super::{GROUP, Plain, agree, change, group, invite, key, remove};
use crate::{Change, GroupId, Kind, MAX_MEMBERS, MemberList, Received, Refused, Role};
use alloc::vec::Vec;

fn last(changes: &[Change]) -> &Change {
    changes.last().unwrap()
}

#[test]
fn a_group_has_at_most_twenty_members() {
    let others: Vec<(u8, Role)> = (2..=20).map(|who| (who, Role::Member)).collect();
    let (mut list, changes) = group(&others);
    assert_eq!(list.members().len(), MAX_MEMBERS);
    let asked = invite(1, 21, Role::Member, 100, last(&changes));
    assert_eq!(list.receive(asked, &Plain), Err(Refused::Full));
    assert_eq!(list.members().len(), 20);

    // Two invites while there is room for one: the second agreement is refused.
    let (mut list, changes) = group(&others[..18]);
    let first = invite(1, 30, Role::Member, 100, last(&changes));
    let second = invite(1, 31, Role::Member, 101, &first);
    let joined = change(
        30,
        &[],
        102,
        &[&second],
        Kind::Agree {
            invite: first.key().unwrap(),
        },
    );
    let late = change(
        31,
        &[],
        103,
        &[&joined],
        Kind::Agree {
            invite: second.key().unwrap(),
        },
    );
    for change in [first, second, joined] {
        assert_eq!(list.receive(change, &Plain), Ok(Received::Added));
    }
    assert_eq!(list.receive(late, &Plain), Err(Refused::Full));
    assert_eq!(list.members().len(), 20);
    assert!(list.role(&key(31)).is_none());
}

#[test]
fn every_client_checks_every_change_to_the_members() {
    let (mut list, changes) = group(&[(2, Role::Member), (3, Role::Admin)]);
    let after = last(&changes);
    let mut forged = invite(1, 9, Role::Member, 50, after);
    forged.signatures[0].bytes.push(0);
    let mut unsigned = invite(1, 9, Role::Member, 51, after);
    unsigned.signatures.clear();
    let mut moved = invite(1, 9, Role::Member, 52, after);
    moved.kind = Kind::Invite {
        who: key(8),
        role: Role::Owner,
    };
    let mut elsewhere = invite(1, 9, Role::Member, 56, after);
    elsewhere.group = GroupId([1; 16]);
    let rootless = change(1, &[], 58, &[], Kind::Leave);
    let cases = [
        (forged, Refused::BadSignature),
        (unsigned, Refused::BadSignature),
        (moved, Refused::BadSignature),
        (invite(2, 9, Role::Member, 53, after), Refused::NotAnOwner),
        (remove(&[3], 2, 54, after), Refused::NotAnOwner),
        (invite(7, 9, Role::Member, 55, after), Refused::NotAMember),
        (elsewhere, Refused::OtherGroup),
        (change(1, &[], 57, &[], Kind::Create), Refused::NotTheStart),
        (rootless.clone(), Refused::NotTheStart),
        (
            invite(1, 9, Role::Member, 59, &rootless),
            Refused::AfterRefused,
        ),
    ];
    for (change, reason) in cases {
        assert_eq!(list.receive(change, &Plain), Err(reason));
    }
    assert_eq!(list.members().len(), 3);
    assert!(list.invites().is_empty());
}

#[test]
fn a_replayed_change_changes_nothing() {
    let (mut list, changes) = group(&[(2, Role::Member)]);
    let removed = remove(&[1], 2, 40, last(&changes));
    assert_eq!(list.receive(removed, &Plain), Ok(Received::Added));
    for old in changes {
        assert_eq!(list.receive(old, &Plain), Ok(Received::Known));
    }
    assert!(list.role(&key(2)).is_none());
}

#[test]
fn nobody_joins_without_agreeing() {
    let (mut list, changes) = group(&[]);
    let asked = invite(1, 2, Role::Member, 20, last(&changes));
    assert_eq!(list.receive(asked.clone(), &Plain), Ok(Received::Added));
    assert!(
        list.role(&key(2)).is_none(),
        "an invite alone makes no member"
    );

    let for_someone_else = agree(3, 21, &asked);
    assert_eq!(
        list.receive(for_someone_else, &Plain),
        Err(Refused::NotInvited)
    );
    let by_the_owner = agree(1, 22, &asked);
    assert_eq!(list.receive(by_the_owner, &Plain), Err(Refused::NotInvited));
    assert!(list.role(&key(3)).is_none());

    assert_eq!(
        list.receive(agree(2, 23, &asked), &Plain),
        Ok(Received::Added)
    );
    assert_eq!(list.role(&key(2)), Some(Role::Member));
    assert!(list.invites().is_empty());
    // A second agreement from the same place changes nothing.
    list.receive(agree(2, 24, &asked), &Plain).unwrap();
    assert_eq!(list.members().len(), 2);
}

#[test]
fn removing_an_owner_needs_two_other_owners() {
    let owners = [(2, Role::Owner), (3, Role::Owner), (4, Role::Admin)];
    let (mut list, changes) = group(&owners);
    let after = last(&changes);
    for (by, reason) in [
        (&[1][..], Refused::NeedsTwoOtherOwners),
        (&[1, 4], Refused::NeedsTwoOtherOwners),
        (&[1, 3], Refused::Pointless),
    ] {
        assert_eq!(list.receive(remove(by, 3, 60, after), &Plain), Err(reason));
    }
    assert_eq!(
        list.receive(remove(&[1, 2], 3, 61, after), &Plain),
        Ok(Received::Added)
    );
    assert!(list.role(&key(3)).is_none());

    // Two owners are left: neither can remove the other now.
    let after = remove(&[1, 2], 3, 61, after);
    assert_eq!(
        list.receive(remove(&[1, 4], 2, 62, &after), &Plain),
        Err(Refused::NeedsTwoOtherOwners)
    );
    assert_eq!(list.role(&key(2)), Some(Role::Owner));
    let members_alone = remove(&[1], 4, 63, &after);
    assert_eq!(list.receive(members_alone, &Plain), Ok(Received::Added));
}

#[test]
fn a_member_leaves_alone() {
    let (mut list, changes) = group(&[(2, Role::Member)]);
    let left = change(2, &[], 30, &[last(&changes)], Kind::Leave);
    assert_eq!(list.receive(left.clone(), &Plain), Ok(Received::Added));
    assert!(list.role(&key(2)).is_none());
    let again = change(2, &[], 31, &[&left], Kind::Leave);
    assert_eq!(list.receive(again, &Plain), Err(Refused::NotAMember));
}

#[test]
fn members_confirm_the_changes_they_have() {
    let (mut list, changes) = group(&[(2, Role::Member), (3, Role::Member)]);
    let asked = invite(1, 4, Role::Member, 40, last(&changes));
    let key_of = asked.key().unwrap();
    list.receive(asked, &Plain).unwrap();
    assert_eq!(list.unconfirmed(&key_of), [key(2), key(3)]);
    list.confirmed_by(&key(2), core::slice::from_ref(&key_of));
    assert_eq!(list.unconfirmed(&key_of), [key(3)]);
    let first = changes[0].key().unwrap();
    assert!(
        list.unconfirmed(&first).is_empty(),
        "an agreement confirms what it follows"
    );
}

#[test]
fn the_list_starts_only_from_a_signed_start() {
    let first = change(1, &[], 1, &[], Kind::Create);
    let mut forged = first.clone();
    forged.signatures[0].bytes[0] ^= 1;
    assert_eq!(
        MemberList::start(forged, &Plain).unwrap_err(),
        Refused::BadSignature
    );
    let not_a_start = change(1, &[], 2, &[&first], Kind::Leave);
    assert!(MemberList::start(not_a_start, &Plain).is_err());
    let list = MemberList::start(first, &Plain).unwrap();
    assert_eq!(
        (list.group(), list.role(&key(1))),
        (GROUP, Some(Role::Owner))
    );
}
