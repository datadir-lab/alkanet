// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Runs a client in the background. Apps bring the randomness and the connection.

use alkanet_crypto_core::{Moment, Random, Sessions};
use alkanet_messaging_core::{Client, Request};
use alkanet_routes_core::Mode;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime};

const TICK: Duration = Duration::from_millis(50);
/// More requests at once wait for the next tick, and then for a retry.
const MAX_REQUESTS: usize = 32;

/// Sends a request over the route it names, and returns the answer, or `None` if there was none.
pub type Connection = dyn Fn(&Request) -> Option<Vec<u8>> + Send + Sync;

struct Shared<S> {
    device: Mutex<(Client<S>, Box<dyn Random + Send>)>,
    connection: Box<Connection>,
    changed: Box<dyn Fn() + Send + Sync>,
    running: AtomicUsize,
    stopped: AtomicBool,
}

/// A running client. Dropping it stops the background work.
pub struct Device<S: Sessions + Send + 'static>(Arc<Shared<S>>);

impl<S: Sessions + Send + 'static> Device<S> {
    /// Starts the background work.
    ///
    /// `routes` are the ones that `connection` can use. `changed` is called when there may be news.
    pub fn start(
        client: Client<S>,
        random: Box<dyn Random + Send>,
        routes: Vec<Mode>,
        connection: Box<Connection>,
        changed: Box<dyn Fn() + Send + Sync>,
    ) -> Self {
        let shared = Arc::new(Shared {
            device: Mutex::new((client, random)),
            connection,
            changed,
            running: AtomicUsize::new(0),
            stopped: AtomicBool::new(false),
        });
        let background = Arc::clone(&shared);
        thread::spawn(move || {
            while !background.stopped.load(Ordering::Relaxed) {
                tick(&background, &routes);
                thread::sleep(TICK);
            }
        });
        Self(shared)
    }

    /// Runs an action of the client now.
    pub fn act<T>(&self, action: impl FnOnce(&mut Client<S>, Moment<'_>) -> T) -> T {
        self.0.act(action)
    }
}

impl<S: Sessions + Send + 'static> Drop for Device<S> {
    fn drop(&mut self) {
        self.0.stopped.store(true, Ordering::Relaxed);
    }
}

impl<S: Sessions + Send + 'static> Shared<S> {
    fn act<T>(&self, action: impl FnOnce(&mut Client<S>, Moment<'_>) -> T) -> T {
        let mut device = self.lock();
        let (client, random) = &mut *device;
        action(
            client,
            Moment {
                now: now(),
                random: &mut **random,
            },
        )
    }

    /// A panic elsewhere must not make the chats unreadable, so a poisoned lock is still used.
    fn lock(&self) -> MutexGuard<'_, (Client<S>, Box<dyn Random + Send>)> {
        self.device.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn tick<S: Sessions + Send + 'static>(shared: &Arc<Shared<S>>, routes: &[Mode]) {
    let due = shared.act(|client, moment| client.due(moment.now, routes));
    for request in due {
        if shared.running.fetch_add(1, Ordering::Relaxed) >= MAX_REQUESTS {
            shared.running.fetch_sub(1, Ordering::Relaxed);
            shared.act(|client, moment| client.answer(request.id, None, moment));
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

fn now() -> u64 {
    let since = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    since.map_or(0, |since| {
        u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
    })
}
