// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The background work sleeps until the client next has work, or until something wakes it (ADR-0071).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

/// The shortest sleep, so that a failed save or a moment in the past cannot make the work spin.
pub(crate) const MIN_PAUSE: Duration = Duration::from_millis(50);
/// The longest sleep. It bounds how late work is when the clock jumps, or the computer was asleep.
pub(crate) const MAX_PAUSE: Duration = Duration::from_secs(30);

/// How long to sleep at `now` when the client next has work at `next`, both in milliseconds of the real clock.
pub(crate) fn pause(next: Option<u64>, now: u64) -> Duration {
    next.map_or(MAX_PAUSE, |next| {
        // One more millisecond, because `now` drops the part of a millisecond that has passed.
        let left = next.saturating_sub(now).saturating_add(1);
        Duration::from_millis(left).clamp(MIN_PAUSE, MAX_PAUSE)
    })
}

/// Wakes the background work. A ring between deciding to sleep and sleeping is not lost.
#[derive(Default)]
pub(crate) struct Bell {
    rung: Mutex<bool>,
    ringing: Condvar,
}

impl Bell {
    /// Wakes the sleeping work, or makes its next sleep end at once. Call it without the lock of the device.
    pub(crate) fn ring(&self) {
        *self.rung.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.ringing.notify_one();
    }

    /// Forgets earlier rings. Call it before reading what the client next has to do.
    pub(crate) fn forget(&self) {
        *self.rung.lock().unwrap_or_else(PoisonError::into_inner) = false;
    }

    /// Sleeps for `pause`, or until a ring, or until `stopped`.
    pub(crate) fn sleep(&self, pause: Duration, stopped: &AtomicBool) {
        let rung = self.rung.lock().unwrap_or_else(PoisonError::into_inner);
        let waiting = |rung: &mut bool| !*rung && !stopped.load(Ordering::Relaxed);
        let result = self.ringing.wait_timeout_while(rung, pause, waiting);
        let (mut rung, _) = result.unwrap_or_else(PoisonError::into_inner);
        *rung = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;
    use std::time::Instant;

    #[test]
    fn the_pause_stays_between_its_limits() {
        assert_eq!(pause(None, 1_000), MAX_PAUSE);
        assert_eq!(pause(Some(0), 1_000), MIN_PAUSE, "a moment in the past");
        assert_eq!(pause(Some(1_000), 1_000), MIN_PAUSE, "now");
        assert_eq!(
            pause(Some(1_010), 1_000),
            MIN_PAUSE,
            "sooner than the shortest"
        );
        assert_eq!(pause(Some(1_999), 1_000), Duration::from_millis(1_000));
        assert_eq!(pause(Some(u64::MAX), 1_000), MAX_PAUSE, "far away");
        assert_eq!(pause(Some(u64::MAX), 0), MAX_PAUSE);
        assert_eq!(pause(Some(0), u64::MAX), MIN_PAUSE);
    }

    #[test]
    fn a_ring_before_the_sleep_is_not_lost() {
        let bell = Bell::default();
        bell.ring();
        let started = Instant::now();
        bell.sleep(MAX_PAUSE, &AtomicBool::new(false));
        assert!(started.elapsed() < MAX_PAUSE / 2);
    }

    #[test]
    fn forgotten_rings_do_not_wake() {
        let bell = Bell::default();
        bell.ring();
        bell.forget();
        let started = Instant::now();
        bell.sleep(MIN_PAUSE, &AtomicBool::new(false));
        assert!(started.elapsed() >= MIN_PAUSE);
    }

    #[test]
    fn a_ring_or_a_stop_wakes_a_sleeper() {
        for stop in [false, true] {
            let (bell, stopped) = (Arc::new(Bell::default()), Arc::new(AtomicBool::new(false)));
            let (sleeper_bell, sleeper_stopped) = (Arc::clone(&bell), Arc::clone(&stopped));
            let started = Instant::now();
            let sleeper = thread::spawn(move || sleeper_bell.sleep(MAX_PAUSE, &sleeper_stopped));
            thread::sleep(MIN_PAUSE);
            if stop {
                stopped.store(true, Ordering::Relaxed);
            }
            bell.ring();
            sleeper.join().unwrap();
            assert!(started.elapsed() < MAX_PAUSE / 2);
        }
    }
}
