// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Runs a client in the background. Apps bring the randomness and the connection.

mod reading;
mod waking;

pub use reading::{Reader, Unopened};

use alkanet_crypto_core::{Moment, Random, Sessions};
use alkanet_messaging_core::{Changes, Client, NotSaved, Place, Records, Request, Store};
use alkanet_routes_core::Mode;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime};
use waking::{Bell, MIN_PAUSE, pause};

/// More requests at once are answered with nothing at once, and wait for a retry.
const MAX_REQUESTS: usize = 32;

/// Sends a request over the route it names, and returns the answer, or `None` if there was none.
pub type Connection = dyn Fn(&Request) -> Option<Vec<u8>> + Send + Sync;

/// What a client needs from the app that runs it.
pub struct Surroundings {
    pub random: Box<dyn Random + Send>,
    /// Where changes are saved, or [`Nowhere`].
    pub store: Box<dyn Store + Send>,
    /// The routes that `connection` can use.
    pub routes: Vec<Mode>,
    pub connection: Box<Connection>,
    /// Called when there may be news.
    pub changed: Box<dyn Fn() + Send + Sync>,
}

/// Forgets everything when the app is closed. Until then, it keeps pictures and recordings, because the client
/// reads them from here (ADR-0054).
#[derive(Default)]
pub struct Nowhere(Records);

impl Store for Nowhere {
    fn save(&mut self, changes: &Changes) -> Result<(), NotSaved> {
        let pieces = changes.records.iter().filter(|(place, _)| place.is_piece());
        let pieces = pieces.map(|(place, value)| (place.clone(), value.clone()));
        let forgotten = changes.forgotten.clone();
        Changes {
            forgotten,
            records: pieces.collect(),
        }
        .apply(&mut self.0);
        Ok(())
    }

    fn read(&mut self, place: &Place) -> Result<Option<Vec<u8>>, NotSaved> {
        Ok(self.0.get(place).cloned())
    }
}

struct Running<S: Sessions> {
    client: Client<S>,
    random: Box<dyn Random + Send>,
    store: Box<dyn Store + Send>,
    problem: Option<NotSaved>,
}

impl<S: Sessions> Running<S> {
    /// Saves what changed. If that fails, the next call tries again.
    fn save(&mut self) {
        let failed = |_| NotSaved("The keys could not be written.".to_owned());
        let result = self.client.changes().map_err(failed).and_then(|changes| {
            if changes.is_empty() {
                return Ok(());
            }
            self.store.save(&changes)
        });
        if result.is_ok() {
            self.client.saved();
        }
        self.problem = result.err();
    }
}

pub(crate) struct Shared<S: Sessions> {
    /// `None` after the app was closed or locked. A late answer must not keep the keys in memory until then.
    device: Mutex<Option<Running<S>>>,
    connection: Box<Connection>,
    changed: Box<dyn Fn() + Send + Sync>,
    running: AtomicUsize,
    stopped: AtomicBool,
    /// Wakes the background work after a command, an answer or the drop (ADR-0071).
    bell: Bell,
}

/// A running client. Dropping it stops the background work, closes the store, and drops the keys at once.
pub struct Device<S: Sessions + Send + 'static>(pub(crate) Arc<Shared<S>>);

impl<S: Sessions + Send + 'static> Device<S> {
    /// Starts the background work.
    pub fn start(client: Client<S>, surroundings: Surroundings) -> Self {
        Self::start_counted(client, surroundings, Box::new(|| ()))
    }

    /// Like [`Device::start`], and calls `woke` each time the background work wakes up. For tests that count
    /// wake-ups (ADR-0071).
    pub fn start_counted(
        client: Client<S>,
        surroundings: Surroundings,
        woke: Box<dyn Fn() + Send + Sync>,
    ) -> Self {
        let routes = surroundings.routes;
        let shared = Arc::new(Shared {
            device: Mutex::new(Some(Running {
                client,
                random: surroundings.random,
                store: surroundings.store,
                problem: None,
            })),
            connection: surroundings.connection,
            changed: surroundings.changed,
            running: AtomicUsize::new(0),
            stopped: AtomicBool::new(false),
            bell: Bell::default(),
        });
        let background = Arc::clone(&shared);
        thread::spawn(move || {
            while !background.stopped.load(Ordering::Relaxed) {
                // A command from here on rings again, and one before is seen below.
                background.bell.forget();
                // Reading the chats also rings, and then there is usually nothing to do.
                if background.has_work(&routes) {
                    tick(&background, &routes);
                }
                let pause = background.pause(&routes);
                background.bell.sleep(pause, &background.stopped);
                woke();
            }
        });
        Self(shared)
    }

    /// Why changes are not saved at the moment. Nothing is sent until they are.
    #[must_use]
    pub fn problem(&self) -> Option<NotSaved> {
        self.0.lock().as_ref()?.problem.clone()
    }

    /// Runs an action of the client now, and saves what it changed.
    ///
    /// # Panics
    /// Never, because only dropping this removes the client.
    pub fn act<T>(&self, action: impl FnOnce(&mut Client<S>, Moment<'_>) -> T) -> T {
        self.0
            .act(action)
            .expect("the client is here until the drop")
    }
}

impl<S: Sessions + Send + 'static> Drop for Device<S> {
    fn drop(&mut self) {
        self.0.stopped.store(true, Ordering::Relaxed);
        let running = self.0.lock().take();
        drop(running);
        self.0.bell.ring();
    }
}

impl<S: Sessions + Send + 'static> Shared<S> {
    /// `None` if the app was closed, and nothing happened.
    fn act<T>(&self, action: impl FnOnce(&mut Client<S>, Moment<'_>) -> T) -> Option<T> {
        let result = {
            let mut device = self.lock();
            let device = device.as_mut()?;
            let Running { client, random, .. } = device;
            let result = action(client, now(&mut **random));
            device.save();
            result
        };
        self.bell.ring();
        Some(result)
    }

    /// Like [`Shared::act`], with the store, for reading pictures and recordings in it.
    pub(crate) fn act_with<T>(
        &self,
        action: impl FnOnce(&mut Client<S>, &mut dyn Store, Moment<'_>) -> T,
    ) -> Option<T> {
        let result = {
            let mut device = self.lock();
            let device = device.as_mut()?;
            let Running {
                client,
                random,
                store,
                ..
            } = device;
            let result = action(client, &mut **store, now(&mut **random));
            device.save();
            result
        };
        self.bell.ring();
        Some(result)
    }

    /// Whether `due` may have work now, or changes wait to be saved again.
    fn has_work(&self, routes: &[Mode]) -> bool {
        let device = self.lock();
        device.as_ref().is_some_and(|device| {
            let due = |at| at <= milliseconds();
            device.problem.is_some() || device.client.next_due(routes).is_some_and(due)
        })
    }

    /// How long the background work sleeps: until the client next has work, within the limits of ADR-0071.
    /// While changes are not saved, it tries again after the shortest pause.
    fn pause(&self, routes: &[Mode]) -> Duration {
        let device = self.lock();
        match device.as_ref() {
            Some(device) if device.problem.is_none() => {
                pause(device.client.next_due(routes), milliseconds())
            }
            _ => MIN_PAUSE,
        }
    }

    /// The requests to send now. There are none while changes are not saved: after a crash, we would not
    /// know what we sent, and could use keys twice.
    fn due(&self, routes: &[Mode]) -> Vec<Request> {
        let mut device = self.lock();
        let Some(device) = device.as_mut() else {
            return Vec::new();
        };
        device.save();
        if device.problem.is_some() {
            return Vec::new();
        }
        let Running { client, random, .. } = device;
        client.due(now(&mut **random), routes)
    }

    /// A panic elsewhere must not make the chats unreadable, so a poisoned lock is still used.
    fn lock(&self) -> MutexGuard<'_, Option<Running<S>>> {
        self.device.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn tick<S: Sessions + Send + 'static>(shared: &Arc<Shared<S>>, routes: &[Mode]) {
    for request in shared.due(routes) {
        if shared.running.fetch_add(1, Ordering::Relaxed) >= MAX_REQUESTS {
            shared.running.fetch_sub(1, Ordering::Relaxed);
            shared.act(|client, moment| client.answer(request.id, None, moment));
            // Not a wake-up: `pause` reads what changed, so a client that asks again at once cannot spin.
            shared.bell.forget();
            continue;
        }
        let shared = Arc::clone(shared);
        thread::spawn(move || {
            let answer = (shared.connection)(&request);
            shared.running.fetch_sub(1, Ordering::Relaxed);
            shared.act(|client, moment| client.answer(request.id, answer.as_deref(), moment));
            (shared.changed)();
        });
    }
}

/// This moment, with the real clock.
pub fn now(random: &mut dyn Random) -> Moment<'_> {
    Moment {
        now: milliseconds(),
        random,
    }
}

fn milliseconds() -> u64 {
    let since = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    since.map_or(0, |since| {
        u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
    })
}
