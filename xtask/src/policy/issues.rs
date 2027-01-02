// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Issues linked from a pull request: finding them, checking them and updating their state.

use super::variable;
use std::process::Command;

const CLOSES: &str = "Closes #";
const PART_OF: &str = "Part of #";
const IN_PROGRESS: &str = "in progress";

/// How issue titles start, as in `.github/ISSUE_TEMPLATE/`.
const KINDS: [&str; 4] = ["Bug: ", "Feature: ", "Epic: ", "Task: "];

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

/// Checks that a description links at least one issue, and that every linked issue is open and says
/// what kind it is. One of them must share the milestone, if there is one to compare.
pub fn check(body: &str, milestone: Option<&str>) -> Result<(), String> {
    let issues = linked(body);
    if issues.is_empty() {
        return Err(format!(
            "Link an issue with a bullet point of its own: `- {CLOSES}12`, or `- {PART_OF}12` if work remains."
        ));
    }
    let repository = variable("GITHUB_REPOSITORY")?;
    let mut milestones = Vec::new();
    for issue in issues {
        let path = format!("repos/{repository}/issues/{issue}");
        let query = "[(if .pull_request then \"a pull request\" else .state end), \
                     (.milestone.title // \"\"), .title] | join(\"\\n\")";
        let answer = gh(&["api", &path, "--jq", query])?;
        milestones.push(check_issue(issue, &answer)?.to_owned());
    }
    let milestones: Vec<&str> = milestones.iter().map(String::as_str).collect();
    milestone.map_or(Ok(()), |milestone| check_milestone(milestone, &milestones))
}

fn check_milestone(milestone: &str, of_issues: &[&str]) -> Result<(), String> {
    if !milestone.is_empty() && of_issues.contains(&milestone) {
        return Ok(());
    }
    Err(format!(
        "Give the pull request the milestone of a linked issue ({}): gh pr edit --milestone \"...\"",
        of_issues.join(", ")
    ))
}

/// Checks an issue, given as lines with its state, milestone and title. Returns the milestone.
fn check_issue(issue: u64, answer: &str) -> Result<&str, String> {
    let mut lines = answer.splitn(3, '\n');
    let mut next = || lines.next().unwrap_or_default();
    let (state, milestone, title) = (next(), next(), next());
    if state != "open" {
        return Err(format!(
            "#{issue} must be an open issue, but it is {state}."
        ));
    }
    if !has_kind(title) {
        return Err(format!(
            "The title of #{issue} must start with one of: {}",
            KINDS.map(str::trim_end).join(" ")
        ));
    }
    Ok(milestone)
}

fn has_kind(title: &str) -> bool {
    KINDS
        .iter()
        .filter_map(|kind| title.strip_prefix(kind))
        .any(|rest| !rest.trim().is_empty())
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

pub(super) fn gh(args: &[&str]) -> Result<String, String> {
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
    use super::{KINDS, check, check_issue, check_milestone, edit, linked};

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
        assert!(check("## Changes\n\n- Add a codec\n", None).is_err());
    }

    #[test]
    fn a_linked_issue_is_open_and_says_its_kind() {
        let answer = "open\n1. Foundation\nFeature: tor route";
        assert_eq!(check_issue(7, answer), Ok("1. Foundation"));
        for answer in [
            "closed\n\nFeature: tor route",
            "a pull request\n\nTask: x",
            "open\n\nTor route",
            "open\n\nFeature: ",
            "open\n\nfeature: tor route",
            "",
        ] {
            assert!(check_issue(7, answer).is_err(), "{answer}");
        }
    }

    #[test]
    fn the_milestone_matches_a_linked_issue() {
        assert_eq!(check_milestone("2. B", &["1. A", "2. B"]), Ok(()));
        for (milestone, issues) in [("", ["1. A"]), ("2. B", ["1. A"]), ("", [""])] {
            assert!(check_milestone(milestone, &issues).is_err(), "{milestone}");
        }
    }

    #[test]
    fn every_kind_has_an_issue_form() {
        let forms = concat!(
            include_str!("../../../.github/ISSUE_TEMPLATE/1-bug-report.yml"),
            include_str!("../../../.github/ISSUE_TEMPLATE/2-feature-request.yml"),
            include_str!("../../../.github/ISSUE_TEMPLATE/3-epic.yml"),
            include_str!("../../../.github/ISSUE_TEMPLATE/4-task.yml"),
        );
        for kind in KINDS {
            assert!(forms.contains(&format!("title: \"{kind}\"")), "{kind}");
        }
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
