// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Issues linked from a pull request: finding them, checking them and updating their state.

use super::variable;
use std::process::Command;

const CLOSES: &str = "Closes #";
const PART_OF: &str = "Part of #";
const IN_PROGRESS: &str = "in progress";

/// Numbers of the issues that the bullet points of a description link to.
pub fn linked(body: &str) -> Vec<u64> {
    body.lines()
        .filter_map(|line| line.trim().strip_prefix("- "))
        .filter_map(|text| {
            text.strip_prefix(CLOSES)
                .or_else(|| text.strip_prefix(PART_OF))
        })
        .filter_map(|number| number.trim().parse().ok())
        .collect()
}

/// Checks that a description links at least one issue, and that every linked issue is open.
pub fn check(body: &str) -> Result<(), String> {
    let issues = linked(body);
    if issues.is_empty() {
        return Err(format!(
            "Link an issue with a bullet point of its own: `- {CLOSES}12`, or `- {PART_OF}12` if work remains."
        ));
    }
    let repository = variable("GITHUB_REPOSITORY")?;
    for issue in issues {
        let path = format!("repos/{repository}/issues/{issue}");
        let kind = "if .pull_request then \"a pull request\" else .state end";
        let state = gh(&["api", &path, "--jq", kind])?;
        if state != "open" {
            return Err(format!(
                "#{issue} must be an open issue, but it is {state}."
            ));
        }
    }
    Ok(())
}

/// Marks linked issues as in progress while a pull request is open, and clears that afterwards.
///
/// GitHub itself closes issues linked with `Closes` when the pull request is merged.
pub fn sync() -> Result<(), String> {
    let author = variable("PR_AUTHOR")?;
    let open = variable("PR_STATE")? == "open";
    for issue in linked(&variable("PR_BODY")?) {
        gh(&edit(&issue.to_string(), &author, open))?;
    }
    Ok(())
}

fn edit<'a>(issue: &'a str, author: &'a str, open: bool) -> Vec<&'a str> {
    if open {
        vec![
            "issue",
            "edit",
            issue,
            "--add-label",
            IN_PROGRESS,
            "--add-assignee",
            author,
        ]
    } else {
        vec!["issue", "edit", issue, "--remove-label", IN_PROGRESS]
    }
}

fn gh(args: &[&str]) -> Result<String, String> {
    let output = Command::new("gh")
        .args(args)
        .output()
        .map_err(|error| format!("cannot run gh: {error}"))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned());
    }
    let error = String::from_utf8_lossy(&output.stderr);
    Err(format!("gh {}: {}", args.join(" "), error.trim()))
}

#[cfg(test)]
mod tests {
    use super::{check, edit, linked};

    #[test]
    fn finds_linked_issues() {
        let body = "## Changes\n\n- Add a codec\n- Closes #12\n- Part of #7\n";
        assert_eq!(linked(body), [12, 7]);
    }

    #[test]
    fn ignores_loose_mentions() {
        for body in [
            "Closes #12",
            "- See #12",
            "- Closes #",
            "- Closes #12 and #13",
            "- closes 12",
        ] {
            assert_eq!(linked(body), [0; 0], "{body}");
        }
    }

    #[test]
    fn a_missing_link_is_an_error() {
        assert!(check("## Changes\n\n- Add a codec\n").is_err());
    }

    #[test]
    fn state_follows_the_pull_request() {
        assert!(edit("7", "ana", true).ends_with(&["--add-assignee", "ana"]));
        assert_eq!(
            edit("7", "ana", false),
            ["issue", "edit", "7", "--remove-label", "in progress"]
        );
    }
}
