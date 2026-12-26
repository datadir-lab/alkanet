// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A simulated person with a device.

use alkanet_crypto_core::{Identity, Moment};
use alkanet_crypto_signal::SignalSessions;
use alkanet_messaging_core::{Client, Profile, Records, Request};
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
    /// How often the app was started. Connections do not survive a restart.
    pub starts: u32,
    random: Seeded,
    /// What is on the simulated disk.
    saved: Records,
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
        let mut person = Self {
            client,
            routes: vec![Mode::Fast],
            starts: 1,
            random,
            saved: Records::new(),
        };
        person.save();
        person
    }

    /// Saves what changed, and checks that nothing was missed.
    ///
    /// # Panics
    /// If something changed that the client did not report.
    pub fn save(&mut self) {
        let changes = self.client.changes().expect("keys can be written");
        changes.apply(&mut self.saved);
        self.client.saved();
        let everything = self.client.everything().expect("keys can be written");
        assert!(self.saved == everything, "a change was not reported");
    }

    /// Stops the app without a warning, and starts it again. Whatever was not saved is gone.
    ///
    /// # Panics
    /// If the saved data is not complete.
    pub fn crash(&mut self) {
        let restored = Client::restore(&self.saved).expect("nothing is damaged");
        self.client = restored.expect("something was saved");
        self.starts += 1;
        let everything = self.client.everything().expect("keys can be written");
        assert!(self.saved == everything, "restoring lost something");
    }

    #[must_use]
    pub fn me(&self) -> Identity {
        self.client.me()
    }

    /// Runs an action of the client at a time, and saves the result.
    pub fn act<T>(
        &mut self,
        now: u64,
        action: impl FnOnce(&mut Client<SignalSessions>, Moment<'_>) -> T,
    ) -> T {
        let result = self.act_unsaved(now, action);
        self.save();
        result
    }

    /// Runs an action without saving, for a crash right after it.
    pub fn act_unsaved<T>(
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
