// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What a group implementation offers the exam. The model in this crate implements it; `src/groups`
//! must too.

use crate::change::Action;
use crate::people::{Keyring, Person, Signer};
use crate::rules::Roles;
use std::collections::BTreeSet;
use std::time::Duration;

/// Wire bytes and the person they are for.
pub type Outgoing = Vec<(Person, Vec<u8>)>;

/// The keys a device starts with.
#[derive(Clone, Debug)]
pub struct Keys {
    pub ring: Keyring,
    pub own: Signer,
}

/// One person's device in a group.
pub trait Candidate {
    fn join(keys: Keys) -> Self;

    /// Starts a group with this person as its only owner.
    fn create(&mut self) -> Outgoing;

    /// A change signed by this person, with room for the signatures of `cosigners`. Sends nothing.
    fn draft(&mut self, action: &Action, cosigners: &[Person]) -> Vec<u8>;

    /// Adds this person's signature to a draft.
    fn cosign(&mut self, draft: &[u8]) -> Vec<u8>;

    /// Applies a draft here, if the rules allow it, and sends it to everyone.
    fn publish(&mut self, draft: &[u8]) -> Outgoing;

    fn write(&mut self, text: &str) -> Outgoing;

    /// Takes any wire bytes, also those meant for someone else.
    fn receive(&mut self, bytes: &[u8]);

    /// Called regularly: sends again what has not arrived.
    fn tick(&mut self, now: Duration) -> Outgoing;

    /// The texts this person can read now.
    fn read(&self) -> BTreeSet<String>;

    fn roles(&self) -> Roles;

    /// Members who have not yet seen every removal.
    fn not_seen_removal(&self) -> BTreeSet<Person>;

    /// People this device keeps up to date, including those who were removed.
    fn contacts(&self) -> BTreeSet<Person>;

    /// The same on two devices that know the same changes; 0 for a device that knows none.
    fn fingerprint(&self) -> u64;

    /// People who have not yet confirmed a text from here.
    fn waiting_for(&self) -> BTreeSet<Person>;
}
