// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Pull requests: title, commits, description, linked issues, milestone, sign-off and assignee.

use super::{attribution, commit, history, issues, signoff, variable};

const SECTIONS: [&str; 2] = ["## Changes", "## Known risks"];

pub const FORMAT: &str = "\
A pull request description has exactly two sections, containing only bullet points:

## Changes

- What changed
- Closes #12 (or `Part of #12` if work remains; one issue per bullet point)

## Known risks

- What could go wrong, or \"None\"";

/// Checks the pull request that CI describes in environment variables.
pub fn check_environment() -> Result<(), String> {
    // The issue key of the maintainers' tracker is optional, so outside contributors can leave it out.
    commit::check_title(&variable("PR_TITLE")?, false)?;
    history::check_pull_request()?;
    // Dependency bots write their own descriptions and cannot be assigned.
    if variable("PR_AUTHOR_TYPE")? == "Bot" {
        return Ok(());
    }
    let body = variable("PR_BODY")?;
    check_body(&body)?;
    signoff::check_environment()?;
    if variable("PR_FROM_FORK")? == "true" {
        // GitHub does not let outside contributors assign themselves or set a milestone.
        return issues::check(&body, None);
    }
    issues::check(&body, Some(&variable("PR_MILESTONE")?))?;
    check_assignee(&variable("PR_AUTHOR")?, &variable("PR_ASSIGNEES")?)
}

fn check_assignee(author: &str, assignees: &str) -> Result<(), String> {
    if assignees
        .split_whitespace()
        .any(|assignee| assignee == author)
    {
        return Ok(());
    }
    Err(format!(
        "Assign the pull request to its author: gh pr edit --add-assignee {author}"
    ))
}

pub fn check_body(body: &str) -> Result<(), String> {
    if let Some(found) = attribution::find_phrase(body) {
        return Err(format!("Remove the attribution \"{found}\".\n\n{FORMAT}"));
    }
    let mut bullets: Vec<usize> = Vec::new();
    for line in body.lines().filter(|line| !line.trim().is_empty()) {
        if SECTIONS.get(bullets.len()) == Some(&line.trim_end()) {
            bullets.push(0);
        } else if let Some(count) = bullets.last_mut().filter(|count| belongs(line, **count)) {
            *count += 1;
        } else {
            return Err(format!("Unexpected line: {line}\n\n{FORMAT}"));
        }
    }
    if bullets.len() == SECTIONS.len() && !bullets.contains(&0) {
        return Ok(());
    }
    Err(format!(
        "A section or its bullet points are missing.\n\n{FORMAT}"
    ))
}

/// Whether a line is a bullet point with text, or continues the one above it.
fn belongs(line: &str, bullets_before: usize) -> bool {
    let is_bullet = line
        .trim_start()
        .strip_prefix("- ")
        .is_some_and(|text| !text.trim().is_empty());
    is_bullet || (bullets_before > 0 && line.starts_with("  "))
}

#[cfg(test)]
mod tests {
    use super::{check_assignee, check_body};

    #[test]
    fn accepts_the_two_sections() {
        for body in [
            "## Changes\n\n- One\n- Two\n  continued\n  - nested\n\n## Known risks\n\n- None\n",
            "## Changes\r\n- One\r\n## Known risks\r\n- None",
        ] {
            assert_eq!(check_body(body), Ok(()));
        }
    }

    #[test]
    fn rejects_everything_else() {
        for body in [
            "",
            "## Changes\n- One",
            "## Changes\n- One\n## Known risks",
            "## Changes\n-\n## Known risks\n- None",
            "## Changes\nProse\n## Known risks\n- None",
            "Intro\n## Changes\n- One\n## Known risks\n- None",
            "## Known risks\n- None\n## Changes\n- One",
            "## Changes\n- One\n## Known risks\n- None\n## Testing\n- Yes",
            "## Changes\n- One\n## Known risks\n- None\n\nGenerated with a tool",
            "## Changes\n- Generated with a tool\n## Known risks\n- None",
        ] {
            assert!(check_body(body).is_err(), "{body}");
        }
    }

    #[test]
    fn requires_the_author_as_assignee() {
        assert_eq!(check_assignee("ana", "bo ana"), Ok(()));
        assert!(check_assignee("ana", "").is_err());
        assert!(check_assignee("ana", "anabel").is_err());
    }
}
