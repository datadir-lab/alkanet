// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! People, relays and the network between them.

use crate::person::{Person, START};
use alkanet_crypto_core::Identity;
use alkanet_messaging_core::{Client, Standing, State};
use alkanet_relays_core::{Limits, Mailboxes};
use alkanet_routes_core::Mode;
use std::time::Duration;
use test_support::network::{Conditions, Delivery, Network, Node};
use test_support::random::Random;

/// Relays have the nodes from here on, and people those below.
const FIRST_RELAY: u16 = 1_000;
const STEP: Duration = Duration::from_millis(500);
/// Simulated time after which waiting for something counts as a failure.
const PATIENCE: Duration = Duration::from_secs(3_600);
const SHOWN_EVENTS: usize = 25;
/// The number of a request. The bits above say in which run of the app it was sent.
const REQUEST_BITS: u32 = 32;

pub struct World {
    pub network: Network,
    /// Every request and answer that was delivered, as an observer of all relays sees it.
    pub wire: Vec<Vec<u8>>,
    people: Vec<Person>,
    relays: Vec<Mailboxes>,
    events: Vec<String>,
    seed: u64,
    /// How many of 100 answers crash the app that receives them.
    crashes: u8,
    luck: Random,
}

impl World {
    #[must_use]
    pub fn new(seed: u64, conditions: Conditions) -> Self {
        Self {
            network: Network::new(seed, conditions),
            wire: Vec::new(),
            people: Vec::new(),
            relays: Vec::new(),
            events: Vec::new(),
            seed,
            crashes: 0,
            luck: Random::new(seed),
        }
    }

    pub fn add_relay(&mut self) -> Node {
        self.relays.push(Mailboxes::new(Limits::default()));
        Node(FIRST_RELAY + number(self.relays.len() - 1))
    }

    /// Adds a person who receives at `relay`.
    pub fn add_person(&mut self, name: &str, relay: Node) -> Node {
        let node = Node(number(self.people.len()));
        let seed = self.seed.wrapping_mul(1_000) + u64::from(node.0) + 1;
        self.people.push(Person::new(name, relay_name(relay), seed));
        node
    }

    /// Adds someone who has the identity key of `victim`, but not their account.
    pub fn add_thief(&mut self, victim: Node, relay: Node) -> Node {
        let node = Node(number(self.people.len()));
        let victim = &self.people[usize::from(victim.0)];
        let thief = Person::thief(victim, relay_name(relay), self.seed + 777);
        self.people.push(thief);
        node
    }

    /// Replaces a relay with an empty one, as if it had restarted.
    pub fn restart_relay(&mut self, relay: Node) {
        self.relays[usize::from(relay.0 - FIRST_RELAY)] = Mailboxes::new(Limits::default());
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

    /// `host` invites `guest`, who accepts. Returns when both know each other.
    ///
    /// # Panics
    /// If that does not happen.
    pub fn introduce(&mut self, host: Node, guest: Node) {
        let now = self.now();
        let invite = self.person(host).act(now, Client::invite);
        let invite = invite.expect("invites can be made");
        let accepted = self
            .person(guest)
            .act(now, |client, moment| client.accept(&invite, "Host", moment));
        accepted.expect("the invite is new");
        let (host_id, guest_id) = (self.person(host).me(), self.person(guest).me());
        self.run_until("both know each other", |world| {
            world.standing(host, guest_id) == Some(Standing::Confirmed)
                && world.standing(guest, host_id) == Some(Standing::Confirmed)
        });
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
            self.step();
        }
    }

    /// Lets time pass, to show that something does not happen.
    pub fn run_for(&mut self, duration: Duration) {
        let end = self.network.now() + duration;
        while self.network.now() < end {
            self.step();
        }
    }

    fn step(&mut self) {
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
        let deadline = self.network.now() + STEP;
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
        let kind = bytes.get(1).copied().unwrap_or_default();
        let length = bytes.len();
        let event = format!(
            "{at:>9.2?} {} -> {} #{id} kind {kind}, {length} bytes",
            from.0, to.0
        );
        self.events.push(event);
        self.wire.push(bytes.to_vec());
        let now = self.now();
        if to.0 >= FIRST_RELAY {
            let answer = self.relays[usize::from(to.0 - FIRST_RELAY)].answer(bytes, now);
            self.network.send(*to, *from, &frame(id, &answer));
        } else {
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

/// A direct and an onion address, both with the number of the node.
fn relay_name(relay: Node) -> String {
    let digits = relay.0.to_string();
    let letters = digits.bytes().map(|digit| char::from(digit - b'0' + b'a'));
    let onion: String = letters.chain(std::iter::repeat('z')).take(56).collect();
    format!("{}:1,{onion}.onion:1", relay.0)
}

/// # Panics
/// If the address does not belong to the route.
fn relay_at(address: &str, route: Mode) -> Node {
    let onion = address.strip_suffix(".onion:1");
    assert_eq!(onion.is_some(), route == Mode::Private, "{address}");
    let digits: String = match onion {
        Some(onion) => {
            let letters = onion.bytes().take_while(|letter| *letter != b'z');
            letters
                .map(|letter| char::from(letter - b'a' + b'0'))
                .collect()
        }
        None => address.trim_end_matches(":1").to_owned(),
    };
    Node(digits.parse().expect("relays are named by node"))
}

fn frame(id: u64, bytes: &[u8]) -> Vec<u8> {
    [&id.to_be_bytes(), bytes].concat()
}

fn number(index: usize) -> u16 {
    u16::try_from(index).expect("simulations are small")
}
