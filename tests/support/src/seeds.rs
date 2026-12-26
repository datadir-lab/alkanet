// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Runs a test with many seeds, and names the one that fails.

use std::env;
use std::ops::Range;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// Set this to repeat a single failing run.
pub const VARIABLE: &str = "ALKANET_SEED";

/// Runs `test` with the seeds from 0 up to `count`, or only with the one in [`VARIABLE`].
///
/// # Panics
/// If the test panics, with the seed that repeats it. Also if [`VARIABLE`] is not a number.
pub fn for_each_seed(count: u64, test: impl Fn(u64)) {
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

fn run(seeds: Range<u64>, test: impl Fn(u64)) {
    for seed in seeds {
        let result = catch_unwind(AssertUnwindSafe(|| test(seed)));
        assert!(result.is_ok(), "failed, repeat with {VARIABLE}={seed}");
    }
}

#[cfg(test)]
mod tests {
    use super::{chosen, for_each_seed, run};
    use std::cell::RefCell;

    #[test]
    fn runs_every_seed() {
        let seen = RefCell::new(Vec::new());
        run(0..3, |seed| seen.borrow_mut().push(seed));
        assert_eq!(seen.into_inner(), [0, 1, 2]);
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
