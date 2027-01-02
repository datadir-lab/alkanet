// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A simulated person with a device.

use alkanet_crypto_core::{Identity, Moment, Sessions};
use alkanet_crypto_signal::SignalSessions;
use alkanet_envelope_core::{FormatError, Reader};
use alkanet_messaging_core::{Attachment, Client, Place, Profile, Records, Request};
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

fn now(random: &mut Seeded) -> Moment<'_> {
    Moment { now: START, random }
}

/// How long a record of this kind was before there were accounts. Later parts were added at the end.
fn old_length(kind: u8, value: &[u8]) -> Result<usize, FormatError> {
    let mut reader = Reader::new(value);
    match kind {
        1 => {
            reader.take(2)?;
            reader.sized()?;
            reader.sized()?;
        }
        3 => {
            reader.take(2 + 8 + 32)?;
            reader.sized()?;
            reader.sized()?;
        }
        5 => {
            reader.take(1 + 32)?;
        }
        _ => return Ok(value.len()),
    }
    Ok(value.len() - reader.rest().len())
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
        Self::with(sessions, name, relay, random)
    }

    /// Someone who has the identity key of `victim`, and an account of their own.
    ///
    /// # Panics
    /// If the saved data has another form than expected.
    #[must_use]
    pub fn thief(victim: &Self, relay: String, seed: u64) -> Self {
        let place = Place {
            chat: None,
            key: vec![2],
        };
        let mut keys = Reader::new(&victim.saved[&place][1..]);
        let sessions = SignalSessions::restore(keys.sized().expect("keys are saved"));
        let random = Seeded(Random::new(seed));
        Self::with(sessions.expect("nothing is damaged"), "Ana", relay, random)
    }

    fn with(sessions: SignalSessions, name: &str, relay: String, mut random: Seeded) -> Self {
        let profile = Profile {
            name: name.to_owned(),
            relay,
        };
        let client = Client::new(sessions, profile, Mode::Fast, now(&mut random));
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
        assert_eq!(
            self.client.unsaved_bytes(),
            0,
            "saved pieces stay in memory"
        );
        self.compare("a change was not reported");
    }

    /// Compares what is saved with what the client knows: the records without the bytes of pieces, the places of
    /// the pieces, and every picture and recording read back through the store (ADR-0054).
    fn compare(&self, problem: &str) {
        let everything = self.client.everything().expect("keys can be written");
        let mut saved = self.saved.clone();
        saved.retain(|place, _| !place.is_piece());
        assert!(saved == everything, "{problem}");
        let pieces = self.saved.keys().filter(|place| place.is_piece());
        assert!(pieces.eq(&self.client.pieces()), "{problem}: pieces differ");
        let mut store = self.saved.clone();
        for (with, contact) in self.client.contacts() {
            let whole = contact.messages.iter().filter(|message| {
                message
                    .attachment
                    .as_ref()
                    .is_some_and(Attachment::is_whole)
            });
            for message in whole {
                let reading = self.client.reading(*with, message.id).expect("it is whole");
                let read = reading.join(&mut store).expect("memory can be read");
                assert!(read.is_some(), "{problem}: a picture cannot be read");
            }
        }
    }

    /// Stops the app without a warning, and starts it again. Whatever was not saved is gone.
    ///
    /// # Panics
    /// If the saved data is not complete.
    pub fn crash(&mut self) {
        let restored =
            Client::restore(&self.saved, now(&mut self.random)).expect("nothing is damaged");
        self.client = restored.expect("something was saved");
        self.starts += 1;
        assert_eq!(
            self.client.unsaved_bytes(),
            0,
            "pieces are read from the store"
        );
        self.compare("restoring lost something");
    }

    /// Turns what is saved into what the app wrote before there were accounts, and starts the new app.
    ///
    /// # Panics
    /// If the saved data has another form than expected.
    pub fn update_from_before_accounts(&mut self) {
        // Accounts (8, 9) and numbered events (16, ADR-0072) came later.
        self.saved
            .retain(|place, _| !matches!(place.key[0], 8 | 9 | 16));
        for (place, value) in &mut self.saved {
            let length = old_length(place.key[0], value).expect("we wrote it");
            value.truncate(length);
        }
        let restored = Client::restore(&self.saved, now(&mut self.random));
        self.client = restored.expect("nothing is damaged").expect("not empty");
        self.starts += 1;
        self.save();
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

    /// When [`Person::due`] may return something next, or `None` if not without an answer or a command.
    #[must_use]
    pub fn next_due(&self) -> Option<u64> {
        self.client.next_due(&self.routes)
    }

    /// Saves first, as the driver does: whatever is sent must survive a crash (ADR-0072).
    pub fn due(&mut self, now: u64) -> Vec<Request> {
        self.save();
        let random = &mut self.random;
        self.client.due(Moment { now, random }, &self.routes)
    }
}
