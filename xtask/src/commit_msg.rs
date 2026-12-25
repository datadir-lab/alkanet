//! Commit message and pull request title policy: Conventional Commits, no tool attribution.

const TYPES: &[&str] = &[
    "feat", "fix", "docs", "style", "refactor", "perf", "test", "build", "ci", "chore", "revert",
];

const ATTRIBUTION: &[&str] = &[
    "claude",
    "anthropic",
    "co-authored",
    "coauthored",
    "generated with",
    "\u{1f916}",
];

/// Git appends the diff below this line when `commit --verbose` is used.
const SCISSORS: &str = "# ------------------------ >8 ------------------------";

pub fn check_message(message: &str) -> Result<(), String> {
    let lines: Vec<&str> = message
        .lines()
        .take_while(|line| *line != SCISSORS)
        .filter(|line| !line.starts_with('#'))
        .collect();
    let subject = lines
        .iter()
        .find(|line| !line.trim().is_empty())
        .ok_or("The message is empty.")?;
    check_subject(subject)?;
    check_attribution(&lines.join("\n"))
}

fn check_subject(subject: &str) -> Result<(), String> {
    if is_conventional(subject) {
        return Ok(());
    }
    Err(format!(
        "Not a Conventional Commit: {subject}\n\
         Expected: type(optional scope): description\n\
         Example:  feat(sync): resend unacknowledged envelopes\n\
         Types:    {}",
        TYPES.join(", ")
    ))
}

fn is_conventional(subject: &str) -> bool {
    let Some((head, description)) = subject.split_once(": ") else {
        return false;
    };
    let head = head.strip_suffix('!').unwrap_or(head);
    let kind = match head.split_once('(') {
        None => head,
        Some((kind, rest)) => match rest.strip_suffix(')') {
            Some(scope) if !scope.is_empty() && !scope.contains(['(', ')']) => kind,
            _ => return false,
        },
    };
    TYPES.contains(&kind) && !description.trim().is_empty()
}

fn check_attribution(text: &str) -> Result<(), String> {
    let text = text.to_lowercase();
    let phrase = ATTRIBUTION.iter().find(|phrase| text.contains(**phrase));
    let word = text
        .split(|character: char| !character.is_alphanumeric())
        .find(|word| *word == "ai");
    match phrase.copied().or(word) {
        None => Ok(()),
        Some(found) => Err(format!(
            "Commit messages and titles must not contain tool or co-author attribution: found \"{found}\"."
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::check_message;

    #[test]
    fn accepts_conventional_commits() {
        for message in [
            "feat: add envelopes",
            "fix(sync): resend after restart",
            "refactor(core)!: rename the event type",
            "docs: explain modes\n\nA longer body: with details.",
            "# a comment\n\nchore: tidy\n# another comment",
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
            "feat: add envelopes\n\nCo-Authored-By: Someone <a@example.org>",
            "feat: add envelopes\n\nGenerated with a tool",
        ] {
            assert!(check_message(message).is_err(), "{message}");
        }
    }

    #[test]
    fn does_not_match_ai_inside_words() {
        assert_eq!(check_message("fix: wait for the mail relay again"), Ok(()));
    }

    #[test]
    fn ignores_the_verbose_diff() {
        let message = format!("fix: typo\n{}\n+ claude", super::SCISSORS);
        assert_eq!(check_message(&message), Ok(()));
    }
}
