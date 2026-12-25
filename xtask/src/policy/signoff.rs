// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Developer Certificate of Origin: every commit is signed off by its author.

use super::variable;
use std::process::Command;

const FIELD: char = '\u{1f}';
const RECORD: char = '\u{1e}';

/// Checks the commits of the pull request that CI describes.
pub fn check_environment() -> Result<(), String> {
    let range = format!("{}..{}", variable("PR_BASE_SHA")?, variable("PR_HEAD_SHA")?);
    let format = "--format=%h%x1f%ae%x1f%B%x1e";
    let output = Command::new("git")
        .args(["log", "--no-merges", format, &range])
        .output()
        .map_err(|error| format!("cannot run git: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "git log {range}: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    check_log(&String::from_utf8_lossy(&output.stdout))
}

fn check_log(log: &str) -> Result<(), String> {
    let commits: Vec<&str> = log
        .split(RECORD)
        .map(str::trim)
        .filter(|commit| !commit.is_empty())
        .collect();
    if commits.is_empty() {
        return Err("The pull request has no commits to check.".to_owned());
    }
    let missing: Vec<&str> = commits
        .iter()
        .filter(|commit| !is_signed(commit))
        .map(|commit| commit.split(FIELD).next().unwrap_or_default())
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    Err(format!(
        "Not signed off by the author: {}\n\
         Read the DCO file, then run: git rebase --signoff origin/main",
        missing.join(", ")
    ))
}

fn is_signed(commit: &str) -> bool {
    let mut fields = commit.splitn(3, FIELD).skip(1);
    let (Some(email), Some(message)) = (fields.next(), fields.next()) else {
        return false;
    };
    message
        .lines()
        .filter_map(|line| line.strip_prefix("Signed-off-by: "))
        .any(|signer| signer.trim_end().ends_with(&format!(" <{email}>")))
}

#[cfg(test)]
mod tests {
    use super::check_log;

    fn commit(hash: &str, message: &str) -> String {
        format!("{hash}\u{1f}ana@example.org\u{1f}{message}\u{1e}\n")
    }

    #[test]
    fn accepts_signed_commits() {
        let signed = commit("a1", "fix: x\n\nSigned-off-by: Ana <ana@example.org>\n");
        assert_eq!(check_log(&signed.repeat(2)), Ok(()));
    }

    #[test]
    fn names_every_unsigned_commit() {
        let log = [
            commit("a1", "fix: x\n\nSigned-off-by: Ana <ana@example.org>"),
            commit("b2", "fix: y"),
            commit("c3", "fix: z\n\nSigned-off-by: Bo <bo@example.org>"),
        ];
        let error = check_log(&log.concat()).unwrap_err();
        assert!(error.contains("b2, c3") && !error.contains("a1"), "{error}");
    }

    #[test]
    fn an_empty_range_is_an_error() {
        assert!(check_log("\n").is_err());
    }
}
