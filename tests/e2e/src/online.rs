// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! People with real devices and connections.

use crate::process::after_a_quiet_time;
use alkanet_crypto_core::{Identity, Moment};
use alkanet_crypto_signal::{SignalSessions, SystemRandom};
use alkanet_messaging_core::{Client, Names, Profile, Request, Standing, State};
use alkanet_messaging_driver::{Connection, Device, Nowhere, Surroundings, now};
use alkanet_relays_core::MAX_MESSAGE;
use alkanet_routes_core::Mode;
use alkanet_routes_direct::{ask, exchange};
use alkanet_routes_tor::Tor;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

/// What people call each other when the names do not matter.
pub const NAMES: Names<'_> = Names {
    theirs: "Friend",
    ours: "",
};

/// A person with a device. Started with [`Person::start`], it is in private mode.
pub struct Person {
    pub device: Device<SignalSessions>,
    news: Receiver<()>,
    /// How long [`Person::wait`] waits.
    patience: Duration,
}

impl Person {
    #[must_use]
    pub fn start(name: &str, relay: &str, tor: &Arc<Tor>) -> Self {
        let tor = Arc::clone(tor);
        let connection = move |request: &Request| match request.mode {
            Mode::Fast => ask(&request.relay, &request.bytes, MAX_MESSAGE).ok(),
            Mode::Private => {
                let mut connection = tor.connect(&request.relay, &request.lane.0).ok()?;
                exchange(&mut connection, &request.bytes, MAX_MESSAGE).ok()
            }
        };
        Self::start_with(name, relay, Mode::Private, Box::new(connection))
    }

    /// A person whose device starts in `mode`, and reaches relays through `connection`.
    #[must_use]
    pub fn start_with(name: &str, relay: &str, mode: Mode, connection: Box<Connection>) -> Self {
        let profile = Profile {
            name: name.to_owned(),
            relay: relay.to_owned(),
        };
        let sessions = SignalSessions::new(&mut SystemRandom);
        let client = Client::new(sessions, profile, mode, now(&mut SystemRandom));
        let (sender, news) = channel();
        let surroundings = Surroundings {
            random: Box::new(SystemRandom),
            store: Box::new(Nowhere::default()),
            routes: vec![Mode::Fast, Mode::Private],
            connection,
            changed: Box::new(move || {
                let _ = sender.send(());
            }),
        };
        let device = Device::start(client, surroundings);
        // What they wait for comes in an envelope, maybe into a mailbox that was quiet.
        let patience = after_a_quiet_time(mode);
        Self {
            device,
            news,
            patience,
        }
    }

    /// Accepts an invite of someone, and writes to them at once.
    ///
    /// # Panics
    /// If that is not possible.
    #[must_use]
    pub fn meet(&self, inviter: &Self, text: &str) -> Identity {
        let invite = inviter
            .device
            .act(|client, moment| client.invite("Guest", moment))
            .expect("nothing is full");
        let accept =
            |client: &mut Client<_>, moment: Moment<'_>| client.accept(&invite, NAMES, moment);
        let with = self.device.act(accept).expect("the invite is new");
        let write = |client: &mut Client<_>, moment: Moment<'_>| client.write(with, text, moment);
        self.device.act(write).expect("they are contacts");
        with
    }

    /// Writes to the only contact. This also brings the receipts, which would otherwise take minutes.
    ///
    /// # Panics
    /// If there is no contact.
    pub fn reply(&self, text: &str) {
        let written = self.device.act(|client, moment| {
            let with = *client.contacts().keys().next().expect("they met someone");
            client.write(with, text, moment)
        });
        written.expect("they are contacts");
    }

    /// Waits until someone has used our invite, and accepts them.
    ///
    /// # Panics
    /// If nobody does.
    pub fn allow(&self) {
        let requested = |client: &Client<_>| {
            let mut contacts = client.contacts().iter();
            let found = contacts.find(|(with, one)| one.standing(**with) == Standing::Requested);
            found.map(|(with, _)| *with)
        };
        self.wait("someone used the invite", |client| {
            requested(client).is_some()
        });
        let allowed = self.device.act(|client, moment| {
            let with = requested(client).expect("we just saw them");
            client.allow(with, moment)
        });
        allowed.expect("they wait for it");
    }

    /// Waits until something is true.
    ///
    /// # Panics
    /// If it takes too long.
    pub fn wait(&self, what: &str, reached: impl Fn(&Client<SignalSessions>) -> bool) {
        let start = Instant::now();
        let mut told = false;
        while !self.device.act(|client, _| reached(client)) {
            let waited = start.elapsed();
            assert!(
                waited < self.patience,
                "{what}: not within {:?}",
                self.patience
            );
            // A test program that hangs is stopped without a message of its own (ADR-0060), so a long wait says
            // what it waits for while it still can.
            if !told && waited > self.patience / 2 {
                println!("still waiting after {} s: {what}", waited.as_secs());
                told = true;
            }
            let _ = self.news.recv_timeout(Duration::from_secs(1));
        }
    }
}

/// The states of all messages, in order.
#[must_use]
pub fn states(client: &Client<SignalSessions>) -> Vec<State> {
    let contacts = client.contacts().values();
    let messages = contacts.flat_map(|contact| contact.messages.iter());
    messages.map(|message| message.state).collect()
}

/// How far our own messages got.
#[must_use]
pub fn own_states(client: &Client<SignalSessions>) -> Vec<State> {
    let states = states(client).into_iter();
    states.filter(|state| *state != State::Received).collect()
}
