// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The member list of one group as this client knows it. Every change is checked on arrival.

use crate::format;
use crate::members::{Change, ChangeKey, GroupId, Role};
use crate::merging::{Refused, Resolved, resolve};
use alkanet_crypto_core::{PublicKey, Verifier};
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

/// What happened to a change that was not refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Received {
    /// It counts now.
    Added,
    /// This client had it already. A replayed change changes nothing.
    Known,
    /// It follows changes this client does not have yet, and counts once they arrive.
    Waiting,
}

/// The members of a group, from the signed changes this client has.
#[derive(Clone, Debug)]
pub struct MemberList {
    group: GroupId,
    start: ChangeKey,
    changes: BTreeMap<ChangeKey, Change>,
    refused: BTreeSet<ChangeKey>,
    resolved: Resolved,
    /// The heads of the list that each member said they have.
    confirmed: BTreeMap<PublicKey, BTreeSet<ChangeKey>>,
}

impl MemberList {
    /// Starts from the change that created the group, which an invite brings.
    ///
    /// # Errors
    /// If it is not a signed [`crate::Kind::Create`] without parents.
    pub fn start(first: Change, verifier: &dyn Verifier) -> Result<Self, Refused> {
        let start = first.key().ok_or(Refused::BadSignature)?;
        let mut list = Self {
            group: first.group,
            start,
            changes: BTreeMap::new(),
            refused: BTreeSet::new(),
            resolved: Resolved::default(),
            confirmed: BTreeMap::new(),
        };
        match list.receive(first, verifier)? {
            Received::Added => Ok(list),
            _ => Err(Refused::NotTheStart),
        }
    }

    /// Checks a change and adds it. Two versions of one change: the smaller bytes count, on every client.
    ///
    /// # Errors
    /// If the signatures are wrong, or the change is not allowed after the changes it follows.
    pub fn receive(
        &mut self,
        change: Change,
        verifier: &dyn Verifier,
    ) -> Result<Received, Refused> {
        if change.group != self.group {
            return Err(Refused::OtherGroup);
        }
        if !change.is_signed(verifier) {
            return Err(Refused::BadSignature);
        }
        let key = change.key().ok_or(Refused::BadSignature)?;
        if change
            .parents
            .iter()
            .any(|parent| self.refused.contains(parent))
        {
            self.refused.insert(key);
            return Err(Refused::AfterRefused);
        }
        if let Some(known) = self.changes.get(&key)
            && !is_smaller(&change, known)
        {
            return Ok(Received::Known);
        }
        self.changes.insert(key.clone(), change);
        self.resolved = resolve(&self.start, &self.changes);
        for refused in self.resolved.refused.keys() {
            self.changes.remove(refused);
            self.refused.insert(refused.clone());
        }
        if let Some(reason) = self.resolved.refused.get(&key) {
            return Err(*reason);
        }
        Ok(if self.resolved.valid.contains(&key) {
            Received::Added
        } else {
            Received::Waiting
        })
    }

    #[must_use]
    pub fn group(&self) -> GroupId {
        self.group
    }

    /// The members and their roles.
    #[must_use]
    pub fn members(&self) -> &BTreeMap<PublicKey, Role> {
        &self.resolved.state.members
    }

    #[must_use]
    pub fn role(&self, who: &PublicKey) -> Option<Role> {
        self.members().get(who).copied()
    }

    /// Open invites: whom, and in which role.
    #[must_use]
    pub fn invites(&self) -> &BTreeMap<ChangeKey, (PublicKey, Role)> {
        &self.resolved.state.invites
    }

    /// The changes that count and that no other change follows yet. A new change follows them.
    #[must_use]
    pub fn heads(&self) -> Vec<ChangeKey> {
        let valid = &self.resolved.valid;
        let followed: BTreeSet<&ChangeKey> = valid
            .iter()
            .flat_map(|key| self.changes[key].parents.iter())
            .collect();
        valid
            .iter()
            .filter(|key| !followed.contains(key))
            .cloned()
            .collect()
    }

    /// The changes that count, in the order they apply, to pass on to a new member.
    #[must_use]
    pub fn changes(&self) -> Vec<Change> {
        let order = self.resolved.order.iter();
        order.map(|key| self.changes[key].clone()).collect()
    }

    /// The bytes of [`MemberList::changes`].
    ///
    /// # Errors
    /// If the list is longer than the format allows.
    pub fn encode(&self) -> Result<Vec<u8>, format::FormatError> {
        format::encode_list(&self.changes())
    }

    /// Notes the heads of the list that a member said they have, for example in a message.
    pub fn confirmed_by(&mut self, member: &PublicKey, heads: &[ChangeKey]) {
        let known = heads
            .iter()
            .filter(|head| self.resolved.valid.contains(*head));
        self.confirmed
            .entry(member.clone())
            .or_default()
            .extend(known.cloned());
    }

    /// The members who have not yet shown that they have this change.
    #[must_use]
    pub fn unconfirmed(&self, change: &ChangeKey) -> Vec<PublicKey> {
        let has = |member: &PublicKey| {
            let signed =
                |key: &ChangeKey| self.changes[key].signatures.iter().any(|s| s.by == *member);
            let told =
                |key: &ChangeKey| self.confirmed.get(member).is_some_and(|c| c.contains(key));
            self.resolved.valid.iter().any(|key| {
                let covers = key == change || self.resolved.ancestors[key].contains(change);
                covers && (signed(key) || told(key))
            })
        };
        self.members()
            .keys()
            .filter(|member| !has(member))
            .cloned()
            .collect()
    }
}

fn is_smaller(change: &Change, than: &Change) -> bool {
    let bytes =
        |change: &Change| format::encode_list(core::slice::from_ref(change)).unwrap_or_default();
    bytes(change) < bytes(than)
}
