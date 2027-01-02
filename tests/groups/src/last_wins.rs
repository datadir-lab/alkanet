// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A deliberately wrong model: the last change wins, and one owner can make another. It proves that the
//! exam can fail.

use crate::change::{Action, Body, Change, Id};
use crate::graph::{Graph, Removal};
use crate::people::Role;
use crate::reference::{Resolved, Rules};
use crate::rules::{OwnerPromotion, Roles};
use std::collections::BTreeSet;

/// Applies changes by the clock of their authors, then in the order they were seen, if the authors still hold the role they needed.
pub struct LastWins;

impl Rules for LastWins {
    const PROMOTION: OwnerPromotion = OwnerPromotion::One;

    fn resolve(graph: &Graph, set: &BTreeSet<Id>) -> Resolved {
        let mut ids: Vec<Id> = set.iter().copied().collect();
        ids.sort_by_key(|id| {
            (
                graph.get(*id).change.made_at,
                graph.get(*id).past.len(),
                *id,
            )
        });
        let mut resolved = Resolved::default();
        for id in ids {
            let node = graph.get(id);
            let change = &node.change;
            let holds = |person| {
                resolved
                    .roles
                    .get(person)
                    .is_some_and(|role| *role >= node.needed)
            };
            if matches!(change.body, Body::Create) || change.signers.iter().all(holds) {
                apply(&mut resolved.roles, change);
                resolved.removals.extend(Removal::of(id, change));
            }
        }
        resolved
    }

    fn text_counts(_: &Graph, _: &Resolved, _: &Change, _: &BTreeSet<Id>) -> bool {
        true
    }
}

fn apply(roles: &mut Roles, change: &Change) {
    match &change.body {
        Body::Create => {
            roles.insert(change.author(), Role::Owner);
        }
        Body::Act(Action::Add(person)) => {
            roles.insert(*person, Role::Member);
        }
        Body::Act(Action::Promote(person, role) | Action::Demote(person, role)) => {
            roles.insert(*person, *role);
        }
        Body::Act(Action::Remove(person)) => {
            roles.remove(person);
        }
        Body::Act(Action::Leave) => {
            roles.remove(&change.author());
        }
        Body::Text(_) => {}
    }
}
