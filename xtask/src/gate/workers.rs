// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! How many cores a gate takes. Outside CI a fixed number, so that one gate leaves room for others on the same
//! computer. CI keeps its own numbers. See ADR-0074.

use std::process::Command;

/// Jobs for every Cargo that the gate starts, unless the caller set `CARGO_BUILD_JOBS`.
pub const LOCAL_JOBS: &str = "4";
/// Test programs at the same time.
pub const LOCAL_TEST_PROGRAMS: usize = 2;
/// Test threads in each test program.
pub const LOCAL_TEST_THREADS: &str = "2";

/// Sets the number of jobs on a Cargo command, outside CI.
pub fn limit_cargo(command: &mut Command, in_ci: bool) {
    if let Some(jobs) = cargo_jobs(in_ci, std::env::var_os("CARGO_BUILD_JOBS").is_some()) {
        command.env("CARGO_BUILD_JOBS", jobs);
    }
}

/// Sets the number of test threads on a test program, outside CI.
pub fn limit_tests(command: &mut Command, in_ci: bool) {
    if !in_ci {
        command.env("RUST_TEST_THREADS", LOCAL_TEST_THREADS);
    }
}

fn cargo_jobs(in_ci: bool, caller_set: bool) -> Option<&'static str> {
    (!in_ci && !caller_set).then_some(LOCAL_JOBS)
}

/// How many test programs run at the same time. Each uses several cores itself.
pub fn test_programs(in_ci: bool, cores: usize) -> usize {
    if in_ci {
        cores.clamp(2, 4)
    } else {
        LOCAL_TEST_PROGRAMS
    }
}

#[cfg(test)]
mod tests {
    use super::{LOCAL_TEST_THREADS, cargo_jobs, limit_tests, test_programs};
    use std::ffi::OsStr;
    use std::process::Command;

    #[test]
    fn local_runs_get_fixed_workers_and_ci_keeps_its_own() {
        assert_eq!(cargo_jobs(false, false), Some("4"));
        assert_eq!(cargo_jobs(false, true), None, "the caller's number wins");
        assert_eq!(cargo_jobs(true, false), None);
        assert_eq!(test_programs(false, 12), 2);
        assert_eq!(test_programs(true, 12), 4);
        assert_eq!(test_programs(true, 1), 2);
    }

    #[test]
    fn local_test_programs_get_fixed_threads() {
        let threads = |in_ci| {
            let mut command = Command::new("true");
            limit_tests(&mut command, in_ci);
            let mut envs = command.get_envs();
            envs.find(|(name, _)| *name == OsStr::new("RUST_TEST_THREADS"))
                .and_then(|(_, value)| value.map(OsStr::to_os_string))
        };
        assert_eq!(threads(false), Some(LOCAL_TEST_THREADS.into()));
        assert_eq!(threads(true), None);
    }
}
