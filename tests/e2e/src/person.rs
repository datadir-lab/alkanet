// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A simulated person with a device.

use alkanet_crypto_core::{Identity, Moment};
use alkanet_crypto_signal::SignalSessions;
use alkanet_messaging_core::{Client, Profile, Request};
use alkanet_routes_core::Mode;
use test_support::random::Random;

/// Simulations start at this time, in milliseconds since 1970.
pub const START: u64 = 1_766_700_000_000;

/// Repeatable randomness for a device.
pub struct Seeded(pub Random);

impl alkanet_crypto_core::Random for Seeded {
    fn fill(&mut self, bytes: &mut [u8]) {
        self.0.fill(bytes);
    }
}

pub struct Person {
    pub client: Client<SignalSessions>,
    pub routes: Vec<Mode>,
    random: Seeded,
}

impl Person {
    #[must_use]
    pub fn new(name: &str, relay: String, seed: u64) -> Self {
        let mut random = Seeded(Random::new(seed));
        let sessions = SignalSessions::new(&mut random);
        let profile = Profile {
            name: name.to_owned(),
            relay,
        };
        let client = Client::new(sessions, profile, Mode::Fast);
        Self {
            client,
            routes: vec![Mode::Fast],
            random,
        }
    }

    #[must_use]
    pub fn me(&self) -> Identity {
        self.client.me()
    }

    /// Runs an action of the client at a time.
    pub fn act<T>(
        &mut self,
        now: u64,
        action: impl FnOnce(&mut Client<SignalSessions>, Moment<'_>) -> T,
    ) -> T {
        let random = &mut self.random;
        action(&mut self.client, Moment { now, random })
    }

    pub fn due(&mut self, now: u64) -> Vec<Request> {
        self.client.due(now, &self.routes)
    }
}
