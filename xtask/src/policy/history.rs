// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Checks commits that are already made: those of a pull request, and those that land on `main`.
//! See ADR-0050.

use super::{commit, variable};
use std::process::Command;

const FIELD: char = '\u{1f}';
const RECORD: char = '\u{1e}';
/// What GitHub sends as the commit before the first push of a branch.
const NO_COMMIT: &str = "0000000000000000000000000000000000000000";

/// Every commit of the pull request that CI describes follows the convention.
pub fn check_pull_request() -> Result<(), String> {
    let range = format!("{}..{}", variable("PR_BASE_SHA")?, variable("PR_HEAD_SHA")?);
    check_log(&log(&["--no-merges", &range])?, commit::check_message)
}

/// The headers that a push to `main` added. Squash merges end with ` (#12)`.
pub fn check_main() -> Result<(), String> {
    let (before, after) = (variable("PUSH_BEFORE")?, variable("PUSH_AFTER")?);
    let range = if before == NO_COMMIT || before.is_empty() {
        vec!["-1".to_owned(), after]
    } else {
        vec![format!("{before}..{after}")]
    };
    let range: Vec<&str> = range.iter().map(String::as_str).collect();
    let header = |message: &str| commit::check_landed(message.lines().next().unwrap_or_default());
    check_log(&log(&range)?, header)
}

fn log(range: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .args(["log", "--format=%h%x1f%B%x1e"])
        .args(range)
        .output()
        .map_err(|error| format!("cannot run git: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "git log {}: {}",
            range.join(" "),
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn check_log(log: &str, check: impl Fn(&str) -> Result<(), String>) -> Result<(), String> {
    let commits: Vec<&str> = log
        .split(RECORD)
        .map(|commit| commit.trim_start_matches('\n'))
        .filter(|commit| !commit.trim().is_empty())
        .collect();
    let failures: Vec<String> = commits
        .iter()
        .filter_map(|commit| {
            let (hash, message) = commit.split_once(FIELD)?;
            check(message).err().map(|error| format!("{hash}: {error}"))
        })
        .collect();
    if failures.is_empty() {
        return Ok(());
    }
    Err(format!(
        "{} of {} commits do not follow the convention:\n{}",
        failures.len(),
        commits.len(),
        failures.join("\n")
    ))
}

#[cfg(test)]
mod tests {
    use super::{check_log, commit};

    fn record(hash: &str, message: &str) -> String {
        format!("{hash}\u{1f}{message}\u{1e}\n")
    }

    #[test]
    fn names_every_commit_that_breaks_the_convention() {
        let log = [
            record("a1", "fix: x\n\nRefs: KEY-1\n"),
            record("b2", "Fixed things"),
            record("c3", "fix: y."),
        ]
        .concat();
        let error = check_log(&log, commit::check_message).unwrap_err();
        assert!(error.starts_with("2 of 3"), "{error}");
        assert!(error.contains("b2: ") && error.contains("c3: ") && !error.contains("a1"));
    }

    #[test]
    fn landed_headers_are_checked_without_the_number() {
        let log = record(
            "a1",
            "feat: add envelopes (#12)\n\nSigned-off-by: Ana <a@example.org>",
        );
        let header = |message: &str| commit::check_landed(message.lines().next().unwrap());
        assert_eq!(check_log(&log, header), Ok(()));
    }
}
