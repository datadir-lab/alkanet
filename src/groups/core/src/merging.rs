// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The members that a set of changes gives, the same on every client whatever the order they arrived in.
//!
//! Each change is checked against the members just before it, which only its ancestors decide. Then removals
//! come first: every valid removal counts, and every other change by a member that a removal concurrent with
//! it removes is dropped. The rest is applied in the order of the graph, ties broken by [`ChangeKey`]. Two
//! owners who remove each other both leave.

use crate::members::{Change, ChangeKey, Kind, MAX_MEMBERS, Role};
use alkanet_crypto_core::PublicKey;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

/// Why a change does not count. Every client refuses the same changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// A signature is missing or wrong, or the change has a second form.
    BadSignature,
    /// The change belongs to another group.
    OtherGroup,
    /// Only the first change may create the group, and every other change follows one.
    NotTheStart,
    /// Its author is not a member.
    NotAMember,
    /// Only an owner may invite or remove.
    NotAnOwner,
    /// An agreement to an invite that was not made for its author.
    NotInvited,
    /// The group has [`MAX_MEMBERS`] members.
    Full,
    /// Removing an owner needs the signatures of two other owners.
    NeedsTwoOtherOwners,
    /// It changes nothing, or has signers it does not need.
    Pointless,
    /// It follows a change that was refused.
    AfterRefused,
}

/// The members and the open invites.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub members: BTreeMap<PublicKey, Role>,
    /// Invites by their change, with whom they invite and in which role.
    pub invites: BTreeMap<ChangeKey, (PublicKey, Role)>,
}

/// What a set of changes gives.
#[derive(Clone, Debug, Default)]
pub struct Resolved {
    pub state: State,
    /// The changes that count, closed under their parents.
    pub valid: BTreeSet<ChangeKey>,
    pub refused: BTreeMap<ChangeKey, Refused>,
    /// The ancestors of every change whose parents are all there.
    pub ancestors: BTreeMap<ChangeKey, BTreeSet<ChangeKey>>,
    /// The valid changes in the order they are applied.
    pub order: Vec<ChangeKey>,
}

/// Resolves the changes of a group that starts with `start`. Changes with missing parents wait.
#[must_use]
pub fn resolve(start: &ChangeKey, changes: &BTreeMap<ChangeKey, Change>) -> Resolved {
    let mut resolved = Resolved::default();
    for key in topological(changes) {
        let change = &changes[&key];
        let mut ancestors = BTreeSet::new();
        for parent in &change.parents {
            ancestors.insert(parent.clone());
            ancestors.extend(resolved.ancestors[parent].iter().cloned());
        }
        let verdict = if change.parents.iter().all(|p| resolved.valid.contains(p)) {
            let before = apply(&resolved, changes, &ancestors);
            check(change, &key == start, &before, &ancestors)
        } else {
            Err(Refused::AfterRefused)
        };
        resolved.ancestors.insert(key.clone(), ancestors);
        match verdict {
            Ok(()) => {
                resolved.valid.insert(key.clone());
                resolved.order.push(key);
            }
            Err(reason) => {
                resolved.refused.insert(key, reason);
            }
        }
    }
    let all = resolved.valid.clone();
    resolved.state = apply(&resolved, changes, &all);
    resolved
}

/// The changes whose parents are all there, parents first, ties broken by key.
fn topological(changes: &BTreeMap<ChangeKey, Change>) -> Vec<ChangeKey> {
    let mut missing: BTreeMap<&ChangeKey, usize> = BTreeMap::new();
    let mut children: BTreeMap<&ChangeKey, Vec<&ChangeKey>> = BTreeMap::new();
    let mut ready = BTreeSet::new();
    for (key, change) in changes {
        missing.insert(key, change.parents.len());
        for parent in &change.parents {
            children.entry(parent).or_default().push(key);
        }
        if change.parents.is_empty() {
            ready.insert(key);
        }
    }
    let mut order = Vec::new();
    while let Some(key) = ready.pop_first() {
        order.push(key.clone());
        for child in children.remove(key).unwrap_or_default() {
            let count = missing.entry(child).or_default();
            *count = count.saturating_sub(1);
            if *count == 0 {
                ready.insert(child);
            }
        }
    }
    order
}

/// The state that the valid changes in `set`, closed under parents, give.
fn apply(
    resolved: &Resolved,
    changes: &BTreeMap<ChangeKey, Change>,
    set: &BTreeSet<ChangeKey>,
) -> State {
    let removals: Vec<(&PublicKey, &ChangeKey)> = set
        .iter()
        .filter_map(|key| removed_by(&changes[key]).map(|who| (who, key)))
        .collect();
    let concurrent = |a: &ChangeKey, b: &ChangeKey| {
        a != b && !resolved.ancestors[a].contains(b) && !resolved.ancestors[b].contains(a)
    };
    let mut state = State::default();
    for key in resolved.order.iter().filter(|key| set.contains(*key)) {
        let change = &changes[key];
        let dropped = removed_by(change).is_none()
            && removals
                .iter()
                .any(|(who, removal)| **who == key.author && concurrent(key, removal));
        if !dropped {
            step(&mut state, change, key);
        }
    }
    state
}

/// Whom a removal or leaving takes out.
fn removed_by(change: &Change) -> Option<&PublicKey> {
    match &change.kind {
        Kind::Remove { who } => Some(who),
        Kind::Leave => change.author(),
        _ => None,
    }
}

fn step(state: &mut State, change: &Change, key: &ChangeKey) {
    match &change.kind {
        Kind::Create => {
            state.members.insert(key.author.clone(), Role::Owner);
        }
        Kind::Invite { who, role } => {
            if !state.members.contains_key(who) {
                state.invites.insert(key.clone(), (who.clone(), *role));
            }
        }
        Kind::Agree { invite } => {
            let open = state
                .invites
                .get(invite)
                .filter(|(who, _)| *who == key.author);
            if let Some((who, role)) = open.cloned()
                && state.members.len() < MAX_MEMBERS
            {
                state.invites.retain(|_, (invited, _)| *invited != who);
                state.members.insert(who, role);
            }
        }
        Kind::Remove { .. } | Kind::Leave => {
            if let Some(who) = removed_by(change) {
                state.members.remove(who);
                state.invites.retain(|_, (invited, _)| invited != who);
            }
        }
    }
}

/// Whether a change may follow the members just before it.
fn check(
    change: &Change,
    is_start: bool,
    before: &State,
    ancestors: &BTreeSet<ChangeKey>,
) -> Result<(), Refused> {
    let signers = change.signatures.len();
    let author = &change.signatures[0].by;
    let role = |who: &PublicKey| before.members.get(who).copied();
    let owner = || match role(author) {
        Some(Role::Owner) => Ok(()),
        Some(_) => Err(Refused::NotAnOwner),
        None => Err(Refused::NotAMember),
    };
    let alone = || {
        if signers == 1 {
            Ok(())
        } else {
            Err(Refused::Pointless)
        }
    };
    match &change.kind {
        Kind::Create if is_start && change.parents.is_empty() => alone(),
        Kind::Create => Err(Refused::NotTheStart),
        _ if change.parents.is_empty() => Err(Refused::NotTheStart),
        Kind::Invite { who, .. } => {
            owner()?;
            alone()?;
            room(before, role(who).is_none())
        }
        Kind::Agree { invite } => {
            alone()?;
            let open = before.invites.get(invite);
            if !ancestors.contains(invite) || open.is_none_or(|(who, _)| who != author) {
                return Err(Refused::NotInvited);
            }
            room(before, true)
        }
        Kind::Remove { who } => {
            owner()?;
            removal(change, role(who), &before.members)
        }
        Kind::Leave => role(author).map_or(Err(Refused::NotAMember), |_| alone()),
    }
}

fn room(before: &State, is_new: bool) -> Result<(), Refused> {
    match (is_new, before.members.len() < MAX_MEMBERS) {
        (false, _) => Err(Refused::Pointless),
        (true, false) => Err(Refused::Full),
        (true, true) => Ok(()),
    }
}

/// An owner removes a member alone, and another owner with a second owner. Nobody removes themselves.
fn removal(
    change: &Change,
    whose: Option<Role>,
    members: &BTreeMap<PublicKey, Role>,
) -> Result<(), Refused> {
    let Kind::Remove { who } = &change.kind else {
        return Err(Refused::Pointless);
    };
    let signers: Vec<&PublicKey> = change.signatures.iter().map(|s| &s.by).collect();
    match whose {
        None => Err(Refused::Pointless),
        _ if signers.contains(&who) => Err(Refused::Pointless),
        Some(Role::Owner) => {
            let owners = signers
                .iter()
                .filter(|signer| members.get(**signer) == Some(&Role::Owner))
                .count();
            if signers.len() == 2 && owners == 2 {
                Ok(())
            } else {
                Err(Refused::NeedsTwoOtherOwners)
            }
        }
        Some(_) if signers.len() == 1 => Ok(()),
        Some(_) => Err(Refused::Pointless),
    }
}
