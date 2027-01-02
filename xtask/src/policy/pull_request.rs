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

/// The title, description, milestone and assignees of a pull request.
struct State {
    title: String,
    body: String,
    milestone: String,
    assignees: String,
}

/// Asks GitHub for the pull request as it is now, one field per line and the description last.
const NOW: &str = "[.title, (.milestone.title // \"\"), ([.assignees[].login] | join(\" \")), (.body // \"\")] | join(\"\\n\")";

impl State {
    /// The state from the event, which can be older than the pull request: several events arrive in
    /// the same second, and every run finishes (see `.github/workflows/pull-request.yml`).
    fn from_event() -> Result<Self, String> {
        Ok(Self {
            title: variable("PR_TITLE")?,
            body: variable("PR_BODY")?,
            milestone: variable("PR_MILESTONE")?,
            assignees: variable("PR_ASSIGNEES")?,
        })
    }

    /// The state now, so every run checks the same pull request whatever event started it.
    fn current() -> Result<Self, String> {
        let Ok(number) = variable("PR_NUMBER") else {
            return Self::from_event();
        };
        let answer = issues::gh(&[
            "pr",
            "view",
            &number,
            "--json",
            "title,milestone,assignees,body",
            "--jq",
            NOW,
        ])?;
        Ok(Self::parse(&answer))
    }

    /// `gh` trims its answer, so empty fields at the end are missing; they count as empty, and the
    /// checks below say what is wrong.
    fn parse(answer: &str) -> Self {
        let mut parts = answer.splitn(4, '\n');
        let mut next = || parts.next().unwrap_or_default().to_owned();
        Self {
            title: next(),
            milestone: next(),
            assignees: next(),
            body: next(),
        }
    }
}

/// Checks the pull request that CI names in environment variables.
pub fn check_environment() -> Result<(), String> {
    let state = State::current()?;
    // The issue key of the maintainers' tracker is optional, so outside contributors can leave it out.
    commit::check_title(&state.title, false)?;
    history::check_pull_request()?;
    // Dependency bots write their own descriptions and cannot be assigned.
    if variable("PR_AUTHOR_TYPE")? == "Bot" {
        return Ok(());
    }
    let body = state.body;
    check_body(&body)?;
    signoff::check_environment()?;
    if variable("PR_FROM_FORK")? == "true" {
        // GitHub does not let outside contributors assign themselves or set a milestone.
        return issues::check(&body, None);
    }
    issues::check(&body, Some(&state.milestone))?;
    check_assignee(&variable("PR_AUTHOR")?, &state.assignees)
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
    use super::{State, check_assignee, check_body};

    #[test]
    fn reads_the_current_state() {
        let state = State::parse("ci: a title\n1. Foundation\nana bo\n## Changes\n\n- One");
        assert_eq!(state.title, "ci: a title");
        assert_eq!(state.milestone, "1. Foundation");
        assert_eq!(state.assignees, "ana bo");
        assert_eq!(state.body, "## Changes\n\n- One");
    }

    #[test]
    fn missing_fields_at_the_end_are_empty() {
        // What `gh` prints, trimmed, for a pull request without milestone, assignee or description.
        for answer in [
            "ci: a title",
            "ci: a title\n1. Foundation",
            "ci: a title\n\nana",
        ] {
            let state = State::parse(answer);
            assert_eq!(state.title, "ci: a title");
            assert_eq!(state.body, "", "{answer}");
            assert!(check_body(&state.body).is_err(), "{answer}");
        }
        assert_eq!(State::parse("ci: a title\n1. Foundation").assignees, "");
    }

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
