// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! People with one device each, on the simulated network of `test-support` (ADR-0017).

use crate::candidate::{Candidate, Keys, Outgoing};
use crate::change::Action;
use crate::people::{Keyring, Person, STRANGER};
use crate::rules::Roles;
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;
use test_support::network::{Conditions, Delivery, Network, Node};
use test_support::random::Random;

/// The result of a scenario: what went wrong, if anything.
pub type Outcome = Result<(), String>;

/// # Errors
/// With `what` if `holds` is false.
pub fn ensure(holds: bool, what: impl FnOnce() -> String) -> Outcome {
    if holds { Ok(()) } else { Err(what()) }
}

/// How often devices send again what has not arrived.
const ROUND: Duration = Duration::from_secs(1);

/// How long devices that can reach each other may take to agree.
const PATIENCE: Duration = Duration::from_mins(30);

pub struct World<C> {
    network: Network,
    devices: BTreeMap<Person, C>,
    /// People who get every wire byte, as an attacker who watches the relays would.
    watchers: BTreeSet<Person>,
    sides: Vec<BTreeSet<Person>>,
}

impl<C: Candidate> World<C> {
    /// A world where `people` know each other's keys, and a stranger whose key nobody knows.
    #[must_use]
    pub fn new(seed: u64, conditions: Conditions, people: &[Person]) -> Self {
        let mut random = Random::new(seed ^ 0x6772_6F75_7073);
        let (ring, signers) = Keyring::new(&mut random, people);
        let stranger = Keyring::stranger(&mut random);
        let devices = signers
            .into_iter()
            .chain([stranger])
            .map(|own| {
                (
                    own.person,
                    C::join(Keys {
                        ring: ring.clone(),
                        own,
                    }),
                )
            })
            .collect();
        Self {
            network: Network::new(seed, conditions),
            devices,
            watchers: BTreeSet::new(),
            sides: Vec::new(),
        }
    }

    fn device(&mut self, person: Person) -> &mut C {
        self.devices
            .get_mut(&person)
            .expect("everyone in a scenario has a device")
    }

    /// The device of someone about to act, with its clock set to now.
    fn actor(&mut self, person: Person) -> &mut C {
        let now = self.network.now();
        let out = self.device(person).tick(now);
        self.send(person, out);
        self.device(person)
    }

    pub fn create(&mut self, owner: Person) {
        let out = self.actor(owner).create();
        self.send(owner, out);
    }

    /// A change by the first of `signers`, signed by all of them, that nobody has seen yet.
    pub fn draft(&mut self, signers: &[Person], action: &Action) -> Vec<u8> {
        let mut draft = self.actor(signers[0]).draft(action, &signers[1..]);
        for cosigner in &signers[1..] {
            draft = self.device(*cosigner).cosign(&draft);
        }
        draft
    }

    pub fn publish(&mut self, author: Person, draft: &[u8]) {
        let out = self.device(author).publish(draft);
        self.send(author, out);
    }

    pub fn change(&mut self, signers: &[Person], action: &Action) {
        let draft = self.draft(signers, action);
        self.publish(signers[0], &draft);
    }

    pub fn write(&mut self, author: Person, text: &str) {
        let out = self.actor(author).write(text);
        self.send(author, out);
    }

    /// Sends bytes from `from` to every device, the way an attacker could.
    pub fn inject(&mut self, from: Person, bytes: &[u8]) {
        let everyone: Vec<Person> = self
            .devices
            .keys()
            .copied()
            .filter(|person| *person != from)
            .collect();
        let out = everyone
            .into_iter()
            .map(|person| (person, bytes.to_vec()))
            .collect();
        self.send(from, out);
    }

    /// From now on, `person` gets every wire byte, also those meant for others.
    pub fn watch(&mut self, person: Person) {
        self.watchers.insert(person);
    }

    pub fn split(&mut self, sides: &[&[Person]]) {
        self.sides = sides
            .iter()
            .map(|side| side.iter().copied().collect())
            .collect();
        let nodes: Vec<Vec<Node>> = sides
            .iter()
            .map(|side| side.iter().map(|p| Node(p.0)).collect())
            .collect();
        let groups: Vec<&[Node]> = nodes.iter().map(Vec::as_slice).collect();
        self.network.split(&groups);
    }

    pub fn heal(&mut self) {
        self.sides.clear();
        self.network.heal();
    }

    /// Lets time pass without anyone doing anything, as when everyone is asleep.
    pub fn pass(&mut self, time: Duration) {
        let until = self.network.now() + time;
        while let Some(delivery) = self.network.next_before(until) {
            self.deliver(&delivery);
        }
    }

    /// Runs until the devices that can reach each other agree, and every text has arrived.
    ///
    /// # Errors
    /// If they do not within half an hour.
    pub fn settle(&mut self) -> Outcome {
        let deadline = self.network.now() + PATIENCE;
        while !self.settled() {
            ensure(self.network.now() < deadline, || {
                "devices did not agree within half an hour".to_owned()
            })?;
            self.round();
        }
        Ok(())
    }

    fn round(&mut self) {
        let end = self.network.now() + ROUND;
        while let Some(delivery) = self.network.next_before(end) {
            self.deliver(&delivery);
        }
        let now = self.network.now();
        let people: Vec<Person> = self.devices.keys().copied().collect();
        for person in people {
            let out = self.device(person).tick(now);
            self.send(person, out);
        }
    }

    fn deliver(&mut self, delivery: &Delivery) {
        let to = Person(delivery.to.0);
        self.device(to).receive(&delivery.bytes);
        let watchers: Vec<Person> = self
            .watchers
            .iter()
            .copied()
            .filter(|person| *person != to)
            .collect();
        for watcher in watchers {
            self.device(watcher).receive(&delivery.bytes);
        }
    }

    fn send(&mut self, from: Person, out: Outgoing) {
        for (to, bytes) in out {
            self.network.send(Node(from.0), Node(to.0), &bytes);
        }
    }

    fn side(&self, person: Person) -> Option<usize> {
        self.sides.iter().position(|side| side.contains(&person))
    }

    fn settled(&self) -> bool {
        self.devices.iter().all(|(person, device)| {
            let near =
                |other: &Person| *other != STRANGER && self.side(*other) == self.side(*person);
            let agree = device.contacts().iter().filter(|c| near(c)).all(|contact| {
                self.devices
                    .get(contact)
                    .is_some_and(|other| other.fingerprint() == device.fingerprint())
            });
            agree && !device.waiting_for().iter().any(near)
        })
    }

    #[must_use]
    pub fn roles(&self, person: Person) -> Roles {
        self.devices[&person].roles()
    }

    #[must_use]
    pub fn read(&self, person: Person) -> BTreeSet<String> {
        self.devices[&person].read()
    }

    #[must_use]
    pub fn not_seen_removal(&self, person: Person) -> BTreeSet<Person> {
        self.devices[&person].not_seen_removal()
    }

    /// The roles that every one of `people` sees.
    ///
    /// # Errors
    /// If two of them see different roles.
    pub fn agree(&self, people: &[Person]) -> Result<Roles, String> {
        let first = self.roles(people[0]);
        for person in &people[1..] {
            let theirs = self.roles(*person);
            ensure(theirs == first, || {
                format!("{:?} sees {first:?}, {person:?} sees {theirs:?}", people[0])
            })?;
        }
        Ok(first)
    }
}
