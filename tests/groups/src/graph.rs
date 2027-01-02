// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The changes to the members that a device has accepted, and what each of them had seen.

use crate::change::{Action, Body, Change, Id};
use crate::people::{Person, Role};
use std::collections::BTreeMap;
use std::collections::BTreeSet;

pub(crate) struct Node {
    pub change: Change,
    /// Every change before this one, not including itself.
    pub past: BTreeSet<Id>,
    /// The role its signers needed when they made it.
    pub needed: Role,
}

#[derive(Default)]
pub(crate) struct Graph {
    nodes: BTreeMap<Id, Node>,
}

impl Graph {
    pub fn get(&self, id: Id) -> &Node {
        &self.nodes[&id]
    }

    pub fn contains(&self, id: Id) -> bool {
        self.nodes.contains_key(&id)
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn ids(&self) -> BTreeSet<Id> {
        self.nodes.keys().copied().collect()
    }

    /// The changes that no other change has seen.
    pub fn heads(&self) -> Vec<Id> {
        let seen: BTreeSet<Id> = self
            .nodes
            .values()
            .flat_map(|node| node.change.seen.clone())
            .collect();
        self.nodes
            .keys()
            .filter(|id| !seen.contains(id))
            .copied()
            .collect()
    }

    /// `ids` and everything before them, or `None` if one of them is unknown.
    pub fn closure(&self, ids: &[Id]) -> Option<BTreeSet<Id>> {
        let mut all = BTreeSet::new();
        for id in ids {
            all.extend(self.nodes.get(id)?.past.iter().copied());
            all.insert(*id);
        }
        Some(all)
    }

    pub fn insert(&mut self, change: Change, needed: Role) {
        let past = self
            .closure(&change.seen)
            .expect("only changes with a known past are inserted");
        self.nodes.insert(
            change.id(),
            Node {
                change,
                past,
                needed,
            },
        );
    }

    /// `set` in an order where every change comes after what it had seen, the same on every device.
    pub fn order(&self, set: &BTreeSet<Id>) -> Vec<Id> {
        let mut ids: Vec<Id> = set.iter().copied().collect();
        ids.sort_by_key(|id| (self.nodes[id].past.len(), *id));
        ids
    }

    /// True if neither change had seen the other.
    pub fn concurrent(&self, one: Id, other: Id) -> bool {
        one != other
            && !self.nodes[&one].past.contains(&other)
            && !self.nodes[&other].past.contains(&one)
    }
}

/// A change that takes a role away: who loses it, and what is left. `None` means no place in the group.
#[derive(Clone, Debug)]
pub(crate) struct Removal {
    pub id: Id,
    pub signers: Vec<Person>,
    pub target: Person,
    pub left: Option<Role>,
}

impl Removal {
    pub fn of(id: Id, change: &Change) -> Option<Self> {
        let (target, left) = match &change.body {
            Body::Act(Action::Remove(person)) => (*person, None),
            Body::Act(Action::Demote(person, role)) => (*person, Some(*role)),
            Body::Act(Action::Leave) => (change.author(), None),
            _ => return None,
        };
        Some(Self {
            id,
            signers: change.signers.clone(),
            target,
            left,
        })
    }
}
