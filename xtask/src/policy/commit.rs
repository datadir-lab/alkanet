// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Commit messages and pull request titles: the shared convention, without tool attribution.
//! The cases in `docs/guardrails/commit-vectors.json` prove it. See ADR-0050.

use super::attribution;

const TYPES: &[&str] = &[
    "feat", "fix", "perf", "refactor", "docs", "test", "build", "ci", "chore", "revert", "style",
    "deps", "release", "ops", "content", "ux", "seo",
];
const MAX_HEADER: usize = 100;
/// The squash commit adds ` (#1234)` to the title.
pub const MAX_TITLE: usize = 90;

/// Git writes these itself, and they never reach `main` after a squash merge.
const IGNORED: &[&str] = &[
    "Merge pull request ",
    "Merge branch ",
    "Merge remote-tracking branch ",
    "Revert \"",
    "fixup! ",
    "squash! ",
    "amend! ",
];

/// Names that make a co-author line tool attribution.
const TOOLS: &[&str] = &[
    "claude",
    "anthropic",
    "codex",
    "openai",
    "gpt",
    "copilot",
    "gemini",
    "ai assistant",
    "multica",
];

/// Git appends the diff below this line when `commit --verbose` is used.
const SCISSORS: &str = "# ------------------------ >8 ------------------------";

pub fn check_file(path: &str) -> Result<(), String> {
    let message =
        std::fs::read_to_string(path).map_err(|error| format!("cannot read {path}: {error}"))?;
    check_message(&message)
}

pub fn check_message(message: &str) -> Result<(), String> {
    let mut lines: Vec<&str> = message
        .lines()
        .take_while(|line| *line != SCISSORS)
        .filter(|line| !line.starts_with('#'))
        .collect();
    while lines.last().is_some_and(|line| line.trim().is_empty()) {
        lines.pop();
    }
    let header = *lines.first().ok_or("The message is empty.")?;
    if is_ignored(header) {
        return Ok(());
    }
    check_header(header)?;
    if lines.get(1).is_some_and(|line| !line.trim().is_empty()) {
        return Err(format!(
            "Leave one empty line between the header and the body.\n{}",
            help()
        ));
    }
    lines
        .iter()
        .skip(1)
        .try_for_each(|line| check_body_line(line))
}

/// A pull request title. The issue key at the end, `(KEY-12)`, is optional. See ADR-0050.
pub fn check_title(title: &str, key_required: bool) -> Result<(), String> {
    let length = title.chars().count();
    if length > MAX_TITLE {
        return Err(format!(
            "The title has {length} characters. The limit is {MAX_TITLE}."
        ));
    }
    if key_required && !ends_with_keys(title) {
        return Err(
            "End the title with the issue key in parentheses, for example ` (KEY-12)`.".to_owned(),
        );
    }
    check_header(title)
}

/// A header as it lands on `main`: the title and ` (#12)`.
pub fn check_landed(header: &str) -> Result<(), String> {
    if is_ignored(header) {
        return Ok(());
    }
    check_header(strip_number(header))
}

fn strip_number(header: &str) -> &str {
    let Some((title, number)) = header.rsplit_once(" (#") else {
        return header;
    };
    let digits = number.strip_suffix(')').unwrap_or_default();
    let is_number = !digits.is_empty() && digits.chars().all(|digit| digit.is_ascii_digit());
    if is_number { title } else { header }
}

fn is_ignored(header: &str) -> bool {
    IGNORED.iter().any(|start| header.starts_with(start)) || is_merge_of_commit(header)
}

/// `Merge 1a2b3c4 into 5d6e7f8`.
fn is_merge_of_commit(header: &str) -> bool {
    header
        .strip_prefix("Merge ")
        .and_then(|rest| rest.split_once(" into "))
        .is_some_and(|(hash, _)| hash.len() >= 7 && hash.chars().all(|c| c.is_ascii_hexdigit()))
}

fn check_header(header: &str) -> Result<(), String> {
    let problem = header_problem(header).or_else(|| {
        attribution::find_mention(header)
            .map(|found| format!("Headers and titles must not name tools: found \"{found}\"."))
    });
    problem.map_or(Ok(()), |problem| Err(format!("{problem}\n{}", help())))
}

fn header_problem(header: &str) -> Option<String> {
    let Some((head, subject)) = header.split_once(": ") else {
        return Some(format!("Not a Conventional Commit: {header}"));
    };
    let head = head.strip_suffix('!').unwrap_or(head);
    let (kind, scope) = match head.split_once('(') {
        None => (head, None),
        Some((kind, rest)) => (kind, Some(rest.strip_suffix(')').unwrap_or("("))),
    };
    if scope.is_some_and(|scope| scope.is_empty() || !scope.chars().all(is_scope_character)) {
        return Some(format!(
            "The scope of \"{header}\" may use only a-z, 0-9 and . _ / , -"
        ));
    }
    if !TYPES.contains(&kind) {
        return Some(format!("\"{kind}\" is not a type."));
    }
    subject_problem(subject).or_else(|| {
        let length = header.chars().count();
        (length > MAX_HEADER)
            .then(|| format!("The header has {length} characters. The limit is {MAX_HEADER}."))
    })
}

fn is_scope_character(character: char) -> bool {
    character.is_ascii_lowercase() || character.is_ascii_digit() || "._/,-".contains(character)
}

fn subject_problem(subject: &str) -> Option<String> {
    if subject.is_empty() || subject.starts_with(char::is_whitespace) {
        return Some("The subject is empty.".to_owned());
    }
    if subject.ends_with('.') {
        return Some("The subject ends with a full stop.".to_owned());
    }
    let has_letters = subject.chars().any(char::is_alphabetic);
    (has_letters && subject.to_uppercase() == subject)
        .then(|| "The subject is all upper case.".to_owned())
}

/// A title ends with ` (KEY-1)` or ` (KEY-1, KEY-2)`.
fn ends_with_keys(title: &str) -> bool {
    let Some(keys) = title
        .strip_suffix(')')
        .and_then(|rest| rest.rsplit_once(" ("))
    else {
        return false;
    };
    keys.1.split(", ").all(is_key)
}

/// `[A-Z][A-Z0-9]{1,9}-[0-9]+`.
fn is_key(key: &str) -> bool {
    let Some((prefix, number)) = key.split_once('-') else {
        return false;
    };
    let starts_with_letter = prefix.starts_with(|c: char| c.is_ascii_uppercase());
    let prefix_ok = (2..=10).contains(&prefix.len())
        && prefix
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
    let number_ok = !number.is_empty() && number.chars().all(|c| c.is_ascii_digit());
    starts_with_letter && prefix_ok && number_ok
}

/// Co-authors who are people are welcome. Tools are not, anywhere in the body.
fn check_body_line(line: &str) -> Result<(), String> {
    let lower = line.to_lowercase();
    let found = if lower.starts_with("co-authored-by:") {
        TOOLS.iter().find(|tool| lower.contains(**tool)).copied()
    } else {
        attribution::find_phrase(line)
    };
    found.map_or(Ok(()), |found| {
        Err(format!(
            "Commit messages must not contain tool attribution: found \"{found}\"."
        ))
    })
}

fn help() -> String {
    format!(
        "Expected: type(optional scope): subject, at most {MAX_HEADER} characters\n\
         Example:  feat(sync): resend unacknowledged envelopes\n\
         Types:    {}\n\
         Rules:    docs/guardrails/workflow.md",
        TYPES.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::{check_landed, check_message, check_title};

    #[test]
    fn accepts_conventional_commits() {
        for message in [
            "feat: add envelopes",
            "fix(sync): resend after restart",
            "refactor(core)!: rename the event type",
            "docs: explain modes\n\nA longer body: with details.",
            "# a comment\nchore: tidy\n# another comment",
            "fix(x): y\n\nCo-Authored-By: Ana Example <ana@example.org>",
        ] {
            assert_eq!(check_message(message), Ok(()), "{message}");
        }
    }

    #[test]
    fn rejects_other_subjects() {
        for message in [
            "",
            "# only a comment",
            "add envelopes",
            "feature: add envelopes",
            "Feat: add envelopes",
            "feat:add envelopes",
            "feat: ",
            "feat(): add envelopes",
            "feat(core: add envelopes",
            "feat (core): add envelopes",
        ] {
            assert!(check_message(message).is_err(), "{message}");
        }
    }

    #[test]
    fn rejects_attribution_anywhere() {
        for message in [
            "feat: add envelopes with AI",
            "feat: add envelopes\n\nCo-Authored-By: Claude <a@example.org>",
            "feat: add envelopes\n\nGenerated with a tool",
        ] {
            assert!(check_message(message).is_err(), "{message}");
        }
    }

    #[test]
    fn ignores_the_verbose_diff() {
        let message = format!("fix: typo\n{}\n+ claude", super::SCISSORS);
        assert_eq!(check_message(&message), Ok(()));
    }

    #[test]
    fn the_key_of_a_title_is_optional_but_must_be_well_formed() {
        assert_eq!(check_title("feat: add envelopes", false), Ok(()));
        assert_eq!(check_title("feat: add envelopes (KEY-12)", true), Ok(()));
        assert!(check_title("feat: add envelopes", true).is_err());
        assert!(check_title("feat: add envelopes (key-12)", true).is_err());
        assert!(check_title(&format!("feat: {}", "a".repeat(85)), false).is_err());
    }

    #[test]
    fn landed_headers_may_end_with_the_number() {
        assert_eq!(check_landed("fix: handle empty picker (#12)"), Ok(()));
        assert!(check_landed("Storefront branding (#844)").is_err());
    }
}
