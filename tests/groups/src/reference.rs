// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The reference model: the membership rules without encryption, with strong removal.

use crate::change::{Action, Body, Change, Id};
use crate::graph::{Graph, Removal};
use crate::people::{Person, Role};
use crate::rules::{OwnerPromotion, Roles};
use std::collections::BTreeSet;

/// The members that follow from a set of changes.
#[derive(Clone, Debug, Default)]
pub(crate) struct Resolved {
    pub roles: Roles,
    /// The removals and demotions that count.
    pub removals: Vec<Removal>,
    /// Every change that counts.
    pub valid: BTreeSet<Id>,
}

/// How a model turns a graph of changes into members.
pub(crate) trait Rules {
    const PROMOTION: OwnerPromotion;

    /// The members after the changes in `set`, which holds everything before each of its changes.
    fn resolve(graph: &Graph, set: &BTreeSet<Id>) -> Resolved;

    /// True if a text that its author was allowed to write still counts. `past` is what it had seen.
    fn text_counts(graph: &Graph, resolved: &Resolved, text: &Change, past: &BTreeSet<Id>) -> bool;
}

/// The rules of `docs/specs/2026-12-31-group-membership-rules.md`.
pub struct Strong;

impl Rules for Strong {
    const PROMOTION: OwnerPromotion = OwnerPromotion::TwoWhenThereAreTwo;

    fn resolve(graph: &Graph, set: &BTreeSet<Id>) -> Resolved {
        let all: Vec<Removal> = graph
            .order(set)
            .into_iter()
            .filter_map(|id| Removal::of(id, &graph.get(id).change))
            .collect();
        // Start from every removal, and work out again which count, until nothing changes. A removal can
        // drop out (its signer's role came only from void changes) and come back (the removal that voided
        // it dropped out). If the removals ever repeat, only those in every state of the cycle count.
        let mut removals = all;
        let mut seen: Vec<BTreeSet<Id>> = Vec::new();
        loop {
            let ids: BTreeSet<Id> = removals.iter().map(|removal| removal.id).collect();
            if let Some(start) = seen.iter().position(|earlier| *earlier == ids) {
                let steady = seen[start..].iter().fold(ids, |kept, state| {
                    kept.intersection(state).copied().collect()
                });
                removals.retain(|removal| steady.contains(&removal.id));
                let valid = counting(graph, set, &removals);
                let roles = fold(graph, &valid, &removals);
                return Resolved {
                    roles,
                    removals,
                    valid,
                };
            }
            seen.push(ids);
            let valid = counting(graph, set, &removals);
            removals = graph
                .order(&valid)
                .into_iter()
                .filter_map(|id| Removal::of(id, &graph.get(id).change))
                .collect();
        }
    }

    fn text_counts(graph: &Graph, resolved: &Resolved, text: &Change, past: &BTreeSet<Id>) -> bool {
        let id = text.id();
        let hit = resolved.removals.iter().any(|removal| {
            let had_seen_text = graph.closure(&[removal.id]).is_some_and(|before| {
                before
                    .iter()
                    .any(|earlier| graph.get(*earlier).change.seen_texts.contains(&id))
            });
            removal.target == text.author()
                && removal.left.is_none()
                && !had_seen_text
                && !past.contains(&removal.id)
        });
        let counted: BTreeSet<Id> = past.intersection(&resolved.valid).copied().collect();
        let author_was_in = fold(graph, &counted, &resolved.removals).contains_key(&text.author());
        !hit && author_was_in
    }
}

/// The changes in `set` that count, given the removals that count so far (rules 3 to 6 and 10).
///
/// A change counts if no removal voids it, and if its signers hold the role it needs in the state made of
/// the changes before it that count. So a change by someone a removed person let in is void as well.
fn counting(graph: &Graph, set: &BTreeSet<Id>, removals: &[Removal]) -> BTreeSet<Id> {
    let mut valid = BTreeSet::new();
    for id in graph.order(set) {
        let node = graph.get(id);
        let voided = if let Some(own) = Removal::of(id, &node.change) {
            removals
                .iter()
                .any(|other| voids_removal(graph, other, &own))
        } else {
            removals
                .iter()
                .any(|removal| change_is_hit(graph, removal, id))
        };
        if voided {
            continue;
        }
        let before: BTreeSet<Id> = node.past.intersection(&valid).copied().collect();
        let roles = fold(graph, &before, removals);
        let holds = |person: &Person| roles.get(person).is_some_and(|role| *role >= node.needed);
        if matches!(node.change.body, Body::Create) || node.change.signers.iter().all(holds) {
            valid.insert(id);
        }
    }
    valid
}

/// The roles after the changes in `valid`, in an order every device shares.
fn fold(graph: &Graph, valid: &BTreeSet<Id>, removals: &[Removal]) -> Roles {
    let mut roles = Roles::new();
    for id in graph.order(valid) {
        apply(&mut roles, graph, removals, id);
    }
    roles
}

/// True if `removal` voids `id`: it takes a role that a signer needed, and neither had seen the other.
fn change_is_hit(graph: &Graph, removal: &Removal, id: Id) -> bool {
    let node = graph.get(id);
    node.change.signers.contains(&removal.target)
        && graph.concurrent(removal.id, id)
        && Some(node.needed) > removal.left
}

/// Rule 4: a removal of a signer voids a removal, unless it is the answer to it.
fn voids_removal(graph: &Graph, other: &Removal, removal: &Removal) -> bool {
    change_is_hit(graph, other, removal.id) && !other.signers.contains(&removal.target)
}

/// Applies a change that counts. Rules 5 and 6: an add or a promotion loses against a removal it had not seen.
fn apply(roles: &mut Roles, graph: &Graph, removals: &[Removal], id: Id) {
    let change = &graph.get(id).change;
    let blocked = |person: Person, only_removals: bool| {
        removals.iter().any(|removal| {
            removal.target == person
                && graph.concurrent(removal.id, id)
                && (removal.left.is_none() || !only_removals)
        })
    };
    match &change.body {
        Body::Create => {
            roles.insert(change.author(), Role::Owner);
        }
        Body::Act(Action::Add(person)) if !blocked(*person, true) => {
            roles.entry(*person).or_insert(Role::Member);
        }
        Body::Act(Action::Promote(person, role)) if !blocked(*person, false) => {
            if let Some(held) = roles.get_mut(person) {
                *held = (*held).max(*role);
            }
        }
        Body::Act(Action::Demote(person, role)) => {
            if let Some(held) = roles.get_mut(person) {
                *held = (*held).min(*role);
            }
        }
        Body::Act(Action::Remove(person)) => {
            roles.remove(person);
        }
        Body::Act(Action::Leave) => {
            roles.remove(&change.author());
        }
        Body::Act(_) | Body::Text(_) => {}
    }
}
