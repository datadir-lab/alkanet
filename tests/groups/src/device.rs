// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A device that follows a model's rules. It checks every change it gets against what the change had seen.

use crate::candidate::Keys;
use crate::change::{Action, Body, Change, Context, Id};
use crate::graph::Graph;
use crate::people::{Person, digest};
use crate::reference::{Resolved, Rules};
use crate::rules::needed;
use crate::wire::{Bundle, Wire};
use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;

/// What another device last said it has.
#[derive(Default)]
pub(crate) struct Known {
    pub heads: Vec<Id>,
}

/// One person's device, following the rules `R`.
pub struct Device<R> {
    pub(crate) keys: Keys,
    pub(crate) now: u64,
    pub(crate) graph: Graph,
    /// Changes that wait for what they had seen.
    pending: Vec<Change>,
    /// Texts by this person, and copies for this person.
    pub(crate) texts: BTreeMap<Id, Change>,
    /// Copies of texts from here that their reader has not confirmed.
    pub(crate) outbox: BTreeMap<(Person, Id), Vec<u8>>,
    pub(crate) known: BTreeMap<Person, Known>,
    /// People who sent something here since the last answer.
    pub(crate) answer: BTreeSet<Person>,
    pub(crate) resolved: Resolved,
    pub(crate) contacts: BTreeSet<Person>,
    rules: PhantomData<R>,
}

#[allow(
    private_bounds,
    reason = "the rules are the model's own; candidates bring theirs"
)]
impl<R: Rules> Device<R> {
    pub(crate) fn new(keys: Keys) -> Self {
        Self {
            keys,
            now: 0,
            graph: Graph::default(),
            pending: Vec::new(),
            texts: BTreeMap::new(),
            outbox: BTreeMap::new(),
            known: BTreeMap::new(),
            answer: BTreeSet::new(),
            resolved: Resolved::default(),
            contacts: BTreeSet::new(),
            rules: PhantomData,
        }
    }

    pub(crate) fn me(&self) -> Person {
        self.keys.own.person
    }

    pub(crate) fn change(&self, cosigners: &[Person], body: Body) -> Change {
        let context = Context {
            seen: self.graph.heads(),
            seen_texts: self.texts.keys().copied().collect(),
            made_at: self.now,
        };
        Change::new(&self.keys.own, cosigners, context, body)
    }

    pub(crate) fn take(&mut self, bytes: &[u8]) {
        match Wire::decode(bytes) {
            Some(Wire::Change(change)) => self.offer(&[change]),
            Some(Wire::Bundle(bundle)) => self.take_bundle(bundle),
            None => {}
        }
    }

    fn take_bundle(&mut self, bundle: Bundle) {
        self.offer(&bundle.changes);
        if bundle.to != self.me() {
            return;
        }
        for bytes in &bundle.copies {
            self.take_copy(bytes);
        }
        let from = bundle.from;
        self.outbox
            .retain(|(to, id), _| *to != from || !bundle.texts.contains(id));
        self.known.insert(
            from,
            Known {
                heads: bundle.heads,
            },
        );
        self.answer.insert(from);
    }

    fn take_copy(&mut self, bytes: &[u8]) {
        let Some(change) = Change::decode(bytes) else {
            return;
        };
        if matches!(change.body, Body::Text(_))
            && change.signers.len() == 1
            && change.verified(&self.keys.ring)
        {
            self.texts.insert(change.id(), change);
        }
    }

    /// Checks signed changes, and keeps those that wait for what they had seen.
    pub(crate) fn offer(&mut self, changes: &[Vec<u8>]) {
        for bytes in changes {
            let Some(change) = Change::decode(bytes) else {
                continue;
            };
            let id = change.id();
            let text = matches!(change.body, Body::Text(_));
            let known =
                self.graph.contains(id) || self.pending.iter().any(|other| other.id() == id);
            if !text && !known && change.verified(&self.keys.ring) {
                self.pending.push(change);
            }
        }
        while let Some(place) = self
            .pending
            .iter()
            .position(|change| self.graph.closure(&change.seen).is_some())
        {
            let change = self.pending.swap_remove(place);
            self.accept(change);
        }
        self.resolved = R::resolve(&self.graph, &self.graph.ids());
    }

    /// Rule 10: a change its signers were not allowed to make, in the state they had seen, is refused.
    fn accept(&mut self, change: Change) {
        let Some(past) = self.graph.closure(&change.seen) else {
            return;
        };
        if matches!(change.body, Body::Create) && !self.graph.is_empty() {
            return;
        }
        let before = R::resolve(&self.graph, &past);
        let Some(role) = needed(&before.roles, &change.signers, &change.body, R::PROMOTION) else {
            return;
        };
        self.contacts.extend(change.signers.iter().copied());
        if let Body::Act(
            Action::Add(person) | Action::Remove(person) | Action::Promote(person, _),
        ) = change.body
        {
            self.contacts.insert(person);
        }
        self.graph.insert(change, role);
    }

    /// True if the text was allowed when it was written, and no removal voids it.
    pub(crate) fn counts(&self, text: &Change) -> bool {
        let Some(past) = self.graph.closure(&text.seen) else {
            return false;
        };
        let before = R::resolve(&self.graph, &past);
        needed(&before.roles, &text.signers, &text.body, R::PROMOTION).is_some()
            && R::text_counts(&self.graph, &self.resolved, text, &past)
    }

    pub(crate) fn graph_fingerprint(&self) -> u64 {
        if self.graph.is_empty() {
            return 0;
        }
        let ids: Vec<u8> = self
            .graph
            .ids()
            .iter()
            .flat_map(|id| id.0.to_be_bytes())
            .collect();
        digest(&[&ids])
    }

    /// A bundle with everything `to` lacks.
    pub(crate) fn bundle(&self, to: Person) -> Vec<u8> {
        let theirs = self
            .known
            .get(&to)
            .and_then(|known| self.graph.closure(&known.heads));
        let missing = |id: &Id| theirs.as_ref().is_none_or(|theirs| !theirs.contains(id));
        let all = self.graph.ids();
        let changes = self.graph.order(&all).into_iter().filter(missing);
        let bundle = Bundle {
            from: self.me(),
            to,
            changes: changes
                .map(|id| self.graph.get(id).change.encode())
                .collect(),
            copies: self
                .outbox
                .iter()
                .filter(|((reader, _), _)| *reader == to)
                .map(|(_, bytes)| bytes.clone())
                .collect(),
            heads: self.graph.heads(),
            texts: self.texts.keys().copied().collect(),
        };
        Wire::Bundle(bundle).encode()
    }
}
