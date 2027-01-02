// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The model devices take the exam through the same interface as a real group would.

use crate::candidate::{Candidate, Keys, Outgoing};
use crate::change::{Action, Body, Change};
use crate::device::Device;
use crate::last_wins::LastWins;
use crate::people::Person;
use crate::reference::{Rules, Strong};
use crate::rules::Roles;
use crate::wire::Wire;
use std::collections::BTreeSet;
use std::time::Duration;

/// A device of the reference model.
pub type Reference = Device<Strong>;

/// A device of the deliberately wrong model.
pub type Wrong = Device<LastWins>;

#[allow(
    private_bounds,
    reason = "the rules are the model's own; candidates bring theirs"
)]
impl<R: Rules> Candidate for Device<R> {
    fn join(keys: Keys) -> Self {
        Self::new(keys)
    }

    fn create(&mut self) -> Outgoing {
        let change = self.change(&[], Body::Create);
        self.offer(&[change.encode()]);
        Vec::new()
    }

    fn draft(&mut self, action: &Action, cosigners: &[Person]) -> Vec<u8> {
        Wire::Change(self.change(cosigners, Body::Act(action.clone())).encode()).encode()
    }

    fn cosign(&mut self, draft: &[u8]) -> Vec<u8> {
        let Some(Wire::Change(bytes)) = Wire::decode(draft) else {
            return draft.to_vec();
        };
        let Some(mut change) = Change::decode(&bytes) else {
            return draft.to_vec();
        };
        change.sign(&self.keys.own);
        Wire::Change(change.encode()).encode()
    }

    fn publish(&mut self, draft: &[u8]) -> Outgoing {
        self.take(draft);
        let me = self.me();
        let others = self.contacts.iter().filter(|person| **person != me);
        others.map(|person| (*person, draft.to_vec())).collect()
    }

    fn write(&mut self, text: &str) -> Outgoing {
        if self.graph.is_empty() {
            return Vec::new();
        }
        let change = self.change(&[], Body::Text(text.to_owned()));
        let id = change.id();
        let bytes = change.encode();
        self.texts.insert(id, change);
        let me = self.me();
        let readers: Vec<Person> = self
            .resolved
            .roles
            .keys()
            .copied()
            .filter(|person| *person != me)
            .collect();
        for reader in &readers {
            self.outbox.insert((*reader, id), bytes.clone());
        }
        readers
            .into_iter()
            .map(|reader| (reader, self.bundle(reader)))
            .collect()
    }

    fn receive(&mut self, bytes: &[u8]) {
        self.take(bytes);
    }

    fn tick(&mut self, now: Duration) -> Outgoing {
        self.now = u64::try_from(now.as_millis()).unwrap_or(u64::MAX);
        let heads = self.graph.heads();
        let me = self.me();
        let behind = |person: &Person| {
            self.known
                .get(person)
                .is_none_or(|known| known.heads != heads)
        };
        let waiting = self.waiting_for();
        let due: Vec<Person> = self
            .contacts
            .iter()
            .copied()
            .filter(|person| *person != me)
            .filter(|person| {
                self.answer.contains(person) || waiting.contains(person) || behind(person)
            })
            .collect();
        self.answer.clear();
        due.into_iter()
            .map(|person| (person, self.bundle(person)))
            .collect()
    }

    fn read(&self) -> BTreeSet<String> {
        let readable = self.texts.values().filter(|text| self.counts(text));
        readable
            .filter_map(|text| match &text.body {
                Body::Text(text) => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    fn roles(&self) -> Roles {
        self.resolved.roles.clone()
    }

    fn not_seen_removal(&self) -> BTreeSet<Person> {
        let me = self.me();
        let removals: Vec<_> = self
            .resolved
            .removals
            .iter()
            .map(|removal| removal.id)
            .collect();
        let has_seen = |person: &Person| {
            let heads = self
                .known
                .get(person)
                .map_or_else(Vec::new, |known| known.heads.clone());
            let seen = self.graph.closure(&heads).unwrap_or_default();
            removals.iter().all(|id| seen.contains(id))
        };
        let members = self
            .resolved
            .roles
            .keys()
            .copied()
            .filter(|person| *person != me);
        members.filter(|person| !has_seen(person)).collect()
    }

    fn contacts(&self) -> BTreeSet<Person> {
        self.contacts.clone()
    }

    fn fingerprint(&self) -> u64 {
        self.graph_fingerprint()
    }

    fn waiting_for(&self) -> BTreeSet<Person> {
        self.outbox.keys().map(|(person, _)| *person).collect()
    }
}
