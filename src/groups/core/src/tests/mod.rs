// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The rules of ADR-0056, with signatures that need no real keys. Real keys are tested in `src/crypto`.

mod format;
mod history;
mod members;
mod merging;
mod plans;

use crate::{Change, ChangeId, Draft, GroupId, Kind, MemberList, Received, Role};
use alkanet_crypto_core::{Identity, PublicKey, Random, Signer, Verifier};
use alloc::vec::Vec;

pub const GROUP: GroupId = GroupId([9; 16]);

/// A person whose signature repeats their key and the statement.
pub struct Person(pub u8);

impl Signer for Person {
    fn public(&self) -> PublicKey {
        PublicKey([self.0; 4].to_vec())
    }

    fn sign(&self, statement: &[u8], _: &mut dyn Random) -> Vec<u8> {
        [&[self.0; 4], statement].concat()
    }
}

/// Accepts exactly what [`Person`] signs.
pub struct Plain;

impl Verifier for Plain {
    fn is_signed(&self, by: &PublicKey, statement: &[u8], signature: &[u8]) -> bool {
        signature == [&by.0, statement].concat()
    }

    fn is_signed_by_identity(&self, _: Identity, _: &[u8], _: &[u8]) -> bool {
        false
    }
}

/// Seeded bytes, the same in every run.
pub struct Counter(pub u64);

impl Random for Counter {
    fn fill(&mut self, bytes: &mut [u8]) {
        for byte in bytes {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            *byte = self.0.to_be_bytes()[0];
        }
    }
}

pub fn key(person: u8) -> PublicKey {
    Person(person).public()
}

/// A change by `author` with `others` signing too, after `parents`. Its id is `id`.
pub fn change(author: u8, others: &[u8], id: u8, parents: &[&Change], kind: Kind) -> Change {
    let people: Vec<Person> = others.iter().map(|other| Person(*other)).collect();
    let others: Vec<&dyn Signer> = people.iter().map(|p| p as &dyn Signer).collect();
    let draft = Draft {
        group: GROUP,
        id: ChangeId([id; 16]),
        parents: parents.iter().filter_map(|parent| parent.key()).collect(),
        kind,
    };
    Change::sign(draft, &Person(author), &others, &mut Counter(1))
}

pub fn invite(owner: u8, who: u8, role: Role, id: u8, after: &Change) -> Change {
    let kind = Kind::Invite {
        who: key(who),
        role,
    };
    change(owner, &[], id, &[after], kind)
}

pub fn agree(who: u8, id: u8, invite: &Change) -> Change {
    let kind = Kind::Agree {
        invite: invite.key().unwrap(),
    };
    change(who, &[], id, &[invite], kind)
}

pub fn remove(by: &[u8], who: u8, id: u8, after: &Change) -> Change {
    change(
        by[0],
        &by[1..],
        id,
        &[after],
        Kind::Remove { who: key(who) },
    )
}

/// A group of person 1 and these members, with the changes that made it, the last one last.
pub fn group(members: &[(u8, Role)]) -> (MemberList, Vec<Change>) {
    let first = change(1, &[], 1, &[], Kind::Create);
    let mut list = MemberList::start(first.clone(), &Plain).unwrap();
    let mut changes = alloc::vec![first];
    for (number, (who, role)) in (10..).step_by(2).zip(members) {
        let asked = invite(1, *who, *role, number, changes.last().unwrap());
        let agreed = agree(*who, number + 1, &asked);
        for change in [asked, agreed] {
            assert_eq!(list.receive(change.clone(), &Plain), Ok(Received::Added));
            changes.push(change);
        }
    }
    (list, changes)
}
