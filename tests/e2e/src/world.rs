// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! People, relays and the network between them.

use crate::person::{Person, START};
use crate::relay::{Relay, relay_at, relay_hosts};
use crate::traffic::Traffic;
use alkanet_crypto_core::Identity;
use alkanet_envelope_core::Address;
use alkanet_messaging_core::{Standing, State};
use alkanet_relays_core::Request;
use alkanet_routes_core::Mode;
use std::time::Duration;
use test_support::network::{Conditions, Delivery, Network, Node};
use test_support::random::Random;

mod jumps;

/// Relays have the nodes from here on, and people those below.
const FIRST_RELAY: u16 = 1_000;
const STEP: Duration = Duration::from_millis(500);
/// Simulated time after which waiting for something counts as a failure.
const PATIENCE: Duration = Duration::from_secs(3_600);
const SHOWN_EVENTS: usize = 25;
/// The number of a request. The bits above say in which run of the app it was sent.
const REQUEST_BITS: u32 = 32;

/// A relay was asked for the next envelope in a mailbox.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    /// Milliseconds since 1970.
    pub at: u64,
    pub relay: Node,
    pub address: Address,
}

pub struct World {
    pub network: Network,
    /// Every request and answer that was delivered, as all relays together can read it.
    pub read_by_relays: Vec<Vec<u8>>,
    /// The same, as someone on the way sees it.
    pub wire: Vec<Vec<u8>>,
    /// What all people sent to relays and got back.
    pub traffic: Traffic,
    /// Every look into a mailbox that reached a relay, as that relay saw it.
    pub looks: Vec<Look>,
    people: Vec<Person>,
    relays: Vec<Relay>,
    events: Vec<String>,
    seed: u64,
    /// How many of 100 answers crash the app that receives them.
    crashes: u8,
    luck: Random,
    /// Whether steps in which nobody has anything due are skipped.
    jumps: bool,
}

impl World {
    #[must_use]
    pub fn new(seed: u64, conditions: Conditions) -> Self {
        Self {
            network: Network::new(seed, conditions),
            read_by_relays: Vec::new(),
            wire: Vec::new(),
            traffic: Traffic::default(),
            looks: Vec::new(),
            people: Vec::new(),
            relays: Vec::new(),
            events: Vec::new(),
            seed,
            crashes: 0,
            luck: Random::new(seed),
            jumps: true,
        }
    }

    pub fn add_relay(&mut self) -> Node {
        self.relays.push(Relay::default());
        Node(FIRST_RELAY + number(self.relays.len() - 1))
    }

    /// Adds a person who receives at `relay`.
    pub fn add_person(&mut self, name: &str, relay: Node) -> Node {
        let node = Node(number(self.people.len()));
        let seed = self.seed.wrapping_mul(1_000) + u64::from(node.0) + 1;
        let relay = self.relay(relay).address(&relay_hosts(relay));
        self.people.push(Person::new(name, relay, seed));
        node
    }

    /// Adds someone who has the identity key of `victim`, but not their account.
    pub fn add_thief(&mut self, victim: Node, relay: Node) -> Node {
        let node = Node(number(self.people.len()));
        let relay = self.relay(relay).address(&relay_hosts(relay));
        let victim = &self.people[usize::from(victim.0)];
        let thief = Person::thief(victim, relay, self.seed + 777);
        self.people.push(thief);
        node
    }

    /// Replaces a relay with an empty one, as if it had restarted.
    pub fn restart_relay(&mut self, relay: Node) {
        self.relay(relay).restart();
    }

    fn relay(&self, relay: Node) -> &Relay {
        &self.relays[usize::from(relay.0 - FIRST_RELAY)]
    }

    /// Someone who is not in this world sends bytes to a relay.
    pub fn send_from_outside(&mut self, relay: Node, bytes: &[u8]) {
        // The answer goes to someone who ignores it.
        self.network.send(Node(0), relay, &frame(u64::MAX, bytes));
    }

    /// Like [`World::send_from_outside`], with a request that is encrypted for the relay.
    pub fn ask_from_outside(&mut self, relay: Node, request: &Request) {
        let sealed = self.relay(relay).seal(request);
        self.send_from_outside(relay, &sealed);
    }

    /// Lets apps crash while they handle this share of answers, before or after saving.
    pub const fn set_crashes(&mut self, percent: u8) {
        self.crashes = percent;
    }

    /// The routes that work for a person from now on. None means offline.
    pub fn set_routes(&mut self, person: Node, routes: &[Mode]) {
        self.person(person).routes = routes.to_vec();
    }

    pub fn person(&mut self, person: Node) -> &mut Person {
        &mut self.people[usize::from(person.0)]
    }

    /// Milliseconds since 1970.
    ///
    /// # Panics
    /// Not within the next million years of simulated time.
    #[must_use]
    pub fn now(&self) -> u64 {
        START + u64::try_from(self.network.now().as_millis()).expect("simulations are short")
    }

    /// What `who` knows about the contact with this identity, if there is one.
    pub fn standing(&mut self, who: Node, with: Identity) -> Option<Standing> {
        let contact = self.person(who).client.contacts().get(&with)?;
        Some(contact.standing(with))
    }

    /// # Panics
    /// If they do not know each other, or the text is too long.
    pub fn write(&mut self, from: Node, to: Node, text: &str) {
        let (now, to) = (self.now(), self.person(to).me());
        let written = self
            .person(from)
            .act(now, |client, moment| client.write(to, text, moment));
        written.expect("they know each other");
    }

    /// The state and text of every message that `who` sees in the chat with `with`.
    pub fn chat(&mut self, who: Node, with: Node) -> Vec<(State, String)> {
        let with = self.person(with).me();
        let contact = self.person(who).client.contacts().get(&with);
        let messages = contact.map(|contact| contact.messages.iter());
        let messages = messages.into_iter().flatten();
        messages
            .map(|message| (message.state, message.text.clone()))
            .collect()
    }

    /// The texts that `who` received from `from`, in order.
    pub fn received(&mut self, who: Node, from: Node) -> Vec<String> {
        let mut chat = self.chat(who, from);
        chat.retain(|(state, _)| *state == State::Received);
        chat.into_iter().map(|(_, text)| text).collect()
    }

    /// The states of the messages that `from` wrote to `to`, in order.
    pub fn states(&mut self, from: Node, to: Node) -> Vec<State> {
        let mut chat = self.chat(from, to);
        chat.retain(|(state, _)| *state != State::Received);
        chat.into_iter().map(|(state, _)| state).collect()
    }

    /// Lets time pass until `reached` is true.
    ///
    /// # Panics
    /// If it is not true after an hour of simulated time. Prints what happened last.
    pub fn run_until(&mut self, what: &str, mut reached: impl FnMut(&mut Self) -> bool) {
        let deadline = self.network.now() + PATIENCE;
        while !reached(self) {
            if self.network.now() >= deadline {
                let start = self.events.len().saturating_sub(SHOWN_EVENTS);
                let last = self.events[start..].join("\n  ");
                panic!(
                    "still waiting for: {what} (seed {})\nlast events:\n  {last}",
                    self.seed
                );
            }
            self.step(deadline);
        }
    }

    /// Lets time pass, to show that something does not happen.
    pub fn run_for(&mut self, duration: Duration) {
        let end = self.network.now() + duration;
        while self.network.now() < end {
            self.step(end);
        }
    }

    /// Steps after `limit` are not skipped.
    fn step(&mut self, limit: Duration) {
        let now = self.now();
        for index in 0..self.people.len() {
            let node = Node(number(index));
            let person = &mut self.people[index];
            let connection = u64::from(person.starts) << REQUEST_BITS;
            for request in person.due(now) {
                let relay = relay_at(&request.relay, request.mode);
                self.network
                    .send(node, relay, &frame(connection | request.id, &request.bytes));
            }
        }
        let deadline = self.step_deadline(limit);
        if let Some(delivery) = self.network.next_before(deadline) {
            self.deliver(&delivery);
        }
    }

    fn deliver(&mut self, delivery: &Delivery) {
        let Delivery {
            at,
            from,
            to,
            bytes,
        } = delivery;
        let (id, bytes) = bytes.split_at(8);
        let id = u64::from_be_bytes(id.try_into().expect("8 bytes"));
        let length = bytes.len();
        let event = format!("{at:>9.2?} {} -> {} #{id}, {length} bytes", from.0, to.0);
        self.events.push(event);
        self.wire.push(bytes.to_vec());
        let now = self.now();
        if to.0 >= FIRST_RELAY {
            self.traffic.count_request(bytes);
            let mut seen = Vec::new();
            let relay = self.relay(*to);
            let answer = relay.answer_and_show(bytes, now, |read| seen.push(read.to_vec()));
            for read in &seen {
                if let Ok(Request::Next { address, .. }) = Request::decode(read) {
                    let (at, relay) = (now, *to);
                    self.looks.push(Look { at, relay, address });
                }
            }
            self.read_by_relays.extend(seen);
            if let Some(answer) = answer {
                self.network.send(*to, *from, &frame(id, &answer));
            }
        } else {
            self.traffic.count_answer(bytes);
            self.answered(*to, id, bytes);
        }
    }

    fn answered(&mut self, who: Node, id: u64, answer: &[u8]) {
        let (now, crash, save) = (
            self.now(),
            self.luck.chance(self.crashes),
            self.luck.chance(50),
        );
        let person = self.person(who);
        if id >> REQUEST_BITS != u64::from(person.starts) {
            self.events.push(format!("{} was restarted since", who.0));
            return;
        }
        let id = id & ((1 << REQUEST_BITS) - 1);
        person.act_unsaved(now, |client, moment| {
            client.answer(id, Some(answer), moment);
        });
        if save || !crash {
            person.save();
        }
        if crash {
            person.crash();
            self.events
                .push(format!("{} crashed, saved: {save}", who.0));
        }
    }
}

fn frame(id: u64, bytes: &[u8]) -> Vec<u8> {
    [&id.to_be_bytes(), bytes].concat()
}

fn number(index: usize) -> u16 {
    u16::try_from(index).expect("simulations are small")
}
