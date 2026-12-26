// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Runs a test with many seeds, and names the one that fails.

use std::env;
use std::ops::Range;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;

/// Set this to repeat a single failing run.
pub const VARIABLE: &str = "ALKANET_SEED";

/// Runs `test` with the seeds from 0 up to `count`, or only with the one in [`VARIABLE`].
///
/// Seeds run at the same time on several threads. Each one is a simulation of its own, so this changes
/// nothing about its result.
///
/// # Panics
/// If the test panics, with the seed that repeats it. Also if [`VARIABLE`] is not a number.
pub fn for_each_seed(count: u64, test: impl Fn(u64) + Sync) {
    assert!(count > 0, "no seeds to run");
    let value = env::var_os(VARIABLE).map(|value| value.to_string_lossy().into_owned());
    run(chosen(value.as_deref(), count), test);
}

fn chosen(value: Option<&str>, count: u64) -> Range<u64> {
    value.map_or(0..count, |value| {
        let seed: u64 = value
            .parse()
            .unwrap_or_else(|_| panic!("{VARIABLE} must be a number, not `{value}`"));
        seed..seed.saturating_add(1)
    })
}

fn run(seeds: Range<u64>, test: impl Fn(u64) + Sync) {
    let next = AtomicU64::new(seeds.start);
    let lowest_failed = AtomicU64::new(u64::MAX);
    let work = || {
        loop {
            let seed = next.fetch_add(1, Ordering::Relaxed);
            if seed >= seeds.end || lowest_failed.load(Ordering::Relaxed) != u64::MAX {
                return;
            }
            if catch_unwind(AssertUnwindSafe(|| test(seed))).is_err() {
                lowest_failed.fetch_min(seed, Ordering::Relaxed);
            }
        }
    };
    let threads = thread::available_parallelism().map_or(1, usize::from);
    let wanted = usize::try_from(seeds.end - seeds.start).unwrap_or(threads);
    thread::scope(|scope| {
        for _ in 0..threads.min(wanted) {
            scope.spawn(work);
        }
    });
    let failed = lowest_failed.into_inner();
    assert!(
        failed == u64::MAX,
        "failed, repeat with {VARIABLE}={failed}"
    );
}

#[cfg(test)]
mod tests {
    use super::{chosen, for_each_seed, run};
    use std::sync::Mutex;

    #[test]
    fn runs_every_seed() {
        let seen = Mutex::new(Vec::new());
        run(0..100, |seed| seen.lock().unwrap().push(seed));
        let mut seen = seen.into_inner().unwrap();
        seen.sort_unstable();
        assert!(seen.into_iter().eq(0..100));
    }

    #[test]
    #[should_panic(expected = "ALKANET_SEED=3")]
    fn a_failure_names_its_seed() {
        run(0..5, |seed| assert_ne!(seed, 3));
    }

    #[test]
    fn one_seed_can_be_repeated() {
        assert_eq!(chosen(None, 4), 0..4);
        assert_eq!(chosen(Some("3"), 4), 3..4);
        assert_eq!(chosen(Some("900"), 4), 900..901);
    }

    #[test]
    #[should_panic(expected = "ALKANET_SEED must be a number")]
    fn a_wrong_seed_is_not_ignored() {
        let _ = chosen(Some("three"), 4);
    }

    #[test]
    #[should_panic(expected = "no seeds")]
    fn no_seeds_is_an_error() {
        for_each_seed(0, |_| ());
    }
}
