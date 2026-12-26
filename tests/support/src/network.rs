// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A network between simulated devices, with its own clock.

use crate::random::Random;
use std::collections::BTreeMap;
use std::time::Duration;

/// A simulated device or relay.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Node(pub u16);

/// How badly the network behaves. Different delays also change the order of messages.
#[derive(Clone, Copy, Debug)]
pub struct Conditions {
    pub shortest_delay: Duration,
    pub longest_delay: Duration,
    pub lost_percent: u8,
    pub duplicated_percent: u8,
}

impl Conditions {
    /// Every message arrives once, in order, after 10 milliseconds.
    pub const PERFECT: Self = Self {
        shortest_delay: Duration::from_millis(10),
        longest_delay: Duration::from_millis(10),
        lost_percent: 0,
        duplicated_percent: 0,
    };

    /// Loses, repeats and reorders many messages.
    pub const POOR: Self = Self {
        shortest_delay: Duration::from_millis(50),
        longest_delay: Duration::from_secs(5),
        lost_percent: 20,
        duplicated_percent: 10,
    };

    fn check(&self) {
        assert!(
            self.shortest_delay <= self.longest_delay,
            "the shortest delay is longer than the longest"
        );
    }
}

/// A message that has arrived.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Delivery {
    /// Time since the start of the simulation.
    pub at: Duration,
    pub from: Node,
    pub to: Node,
    pub bytes: Vec<u8>,
}

/// The network and its clock. Time passes only in [`Network::next_before`].
#[derive(Debug)]
pub struct Network {
    random: Random,
    conditions: Conditions,
    now: Duration,
    /// Messages on their way, by arrival and then by the order they were sent in.
    travelling: BTreeMap<(Duration, u64), Delivery>,
    sent: u64,
    /// The group of each named node during a split.
    groups: BTreeMap<Node, usize>,
}

impl Network {
    /// # Panics
    /// If the shortest delay is longer than the longest.
    #[must_use]
    pub fn new(seed: u64, conditions: Conditions) -> Self {
        conditions.check();
        Self {
            random: Random::new(seed),
            conditions,
            now: Duration::ZERO,
            travelling: BTreeMap::new(),
            sent: 0,
            groups: BTreeMap::new(),
        }
    }

    /// Time since the start of the simulation.
    #[must_use]
    pub const fn now(&self) -> Duration {
        self.now
    }

    /// Changes the conditions for messages sent from now on.
    ///
    /// # Panics
    /// If the shortest delay is longer than the longest.
    pub fn set_conditions(&mut self, conditions: Conditions) {
        conditions.check();
        self.conditions = conditions;
    }

    /// Cuts the network into groups. Nodes that are not named form one more group.
    ///
    /// Messages between groups are lost, including those already on their way when they would arrive.
    pub fn split(&mut self, groups: &[&[Node]]) {
        self.groups.clear();
        for (group, nodes) in groups.iter().enumerate() {
            self.groups.extend(nodes.iter().map(|node| (*node, group)));
        }
    }

    /// Reconnects all nodes. Messages lost during a split stay lost.
    pub fn heal(&mut self) {
        self.groups.clear();
    }

    pub fn send(&mut self, from: Node, to: Node, bytes: &[u8]) {
        let duplicated = self.random.chance(self.conditions.duplicated_percent);
        for _ in 0..=u8::from(duplicated) {
            let lost = self.random.chance(self.conditions.lost_percent);
            let at = self.now + self.delay();
            if lost || !self.connected(from, to) {
                continue;
            }
            let bytes = bytes.to_vec();
            self.travelling.insert(
                (at, self.sent),
                Delivery {
                    at,
                    from,
                    to,
                    bytes,
                },
            );
            self.sent += 1;
        }
    }

    /// Moves the clock to the next arrival, or to `deadline` if nothing arrives by then.
    pub fn next_before(&mut self, deadline: Duration) -> Option<Delivery> {
        while let Some(entry) = self.travelling.first_entry() {
            if entry.key().0 > deadline {
                break;
            }
            let delivery = entry.remove();
            self.now = self.now.max(delivery.at);
            if self.connected(delivery.from, delivery.to) {
                return Some(delivery);
            }
        }
        self.now = self.now.max(deadline);
        None
    }

    fn connected(&self, from: Node, to: Node) -> bool {
        self.groups.get(&from) == self.groups.get(&to)
    }

    fn delay(&mut self) -> Duration {
        let Conditions {
            shortest_delay,
            longest_delay,
            ..
        } = self.conditions;
        let spread = longest_delay.saturating_sub(shortest_delay).as_millis();
        let spread = u64::try_from(spread).expect("a delay in milliseconds fits in 64 bits");
        shortest_delay + Duration::from_millis(self.random.below(spread.saturating_add(1)))
    }
}
