// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Runs tests that share one network.

use crate::network::Network;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::thread;
use std::time::{Duration, Instant};

pub type Test = (&'static str, fn(&Network));

/// Runs the tests at the same time, and returns the names of those that failed. With names on the command line,
/// only tests that contain one of them run, as with other tests in Rust.
///
/// # Panics
/// Not because of a test.
#[must_use]
pub fn run(tests: &[Test], network: &Network) -> Vec<&'static str> {
    let wanted: Vec<String> = std::env::args().skip(1).collect();
    let wanted: Vec<&String> = wanted
        .iter()
        .filter(|word| !word.starts_with('-'))
        .collect();
    let is_wanted =
        |test: &&Test| wanted.is_empty() || wanted.iter().any(|word| test.0.contains(*word));
    thread::scope(|scope| {
        let start = |(name, test): &Test| {
            let (name, test) = (*name, *test);
            // The name is in the message of a panic.
            let thread = thread::Builder::new().name(name.to_owned());
            let test = move || {
                let start = Instant::now();
                let passed = catch_unwind(AssertUnwindSafe(|| test(network))).is_ok();
                let result = if passed { "ok" } else { "FAILED" };
                println!("test {name} ... {result} ({} s)", start.elapsed().as_secs());
                (!passed).then_some(name)
            };
            thread.spawn_scoped(scope, test).expect("a thread starts")
        };
        let running: Vec<_> = tests.iter().filter(is_wanted).map(start).collect();
        let ended = running.into_iter().map(thread::ScopedJoinHandle::join);
        ended
            .filter_map(|name| name.expect("panics are caught"))
            .collect()
    })
}

/// Tries again every second until there is a result.
///
/// # Panics
/// If there is none within the limit.
pub fn retry<T>(what: &str, limit: Duration, attempt: impl Fn() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(result) = attempt() {
            return result;
        }
        assert!(start.elapsed() < limit, "{what}");
        thread::park_timeout(Duration::from_secs(1));
    }
}
