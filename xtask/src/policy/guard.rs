// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Gives agents the pull request rules at the moment they run `gh pr`.
//!
//! This is early feedback, not the enforcement: CI checks the real pull request.

use super::{attribution, pull_request};
use std::io::Read;

pub fn check_stdin() -> Result<(), String> {
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .map_err(|error| format!("cannot read hook input: {error}"))?;
    check_command(command(&input))
}

/// The still-escaped `command` value of the hook's JSON input.
fn command(input: &str) -> &str {
    let tool_input = input
        .split_once("\"tool_input\"")
        .map_or("", |(_, rest)| rest);
    let value = tool_input
        .split_once("\"command\"")
        .and_then(|(_, rest)| rest.split_once('"'))
        .map_or("", |(_, value)| value);
    let mut escaped = false;
    let end = value.find(|character| {
        let ends = character == '"' && !escaped;
        escaped = character == '\\' && !escaped;
        ends
    });
    &value[..end.unwrap_or(value.len())]
}

fn check_command(command: &str) -> Result<(), String> {
    let creates = command.contains("gh pr create");
    if !creates && !command.contains("gh pr edit") {
        return Ok(());
    }
    let mut problems = Vec::new();
    if let Some(found) = attribution::find_phrase(command) {
        problems.push(format!("Remove the attribution \"{found}\"."));
    }
    if creates {
        if ![
            "--assignee @me",
            "--assignee=@me",
            "--assignee \\\"@me",
            "--assignee '@me",
            "-a @me",
        ]
        .iter()
        .any(|flag| command.contains(flag))
        {
            problems.push("Add `--assignee \"@me\"`.".to_owned());
        }
        if !command.contains("--milestone") {
            problems
                .push("Add `--milestone \"...\"`, the milestone of the linked issue.".to_owned());
        }
        let inline = command.contains("## Changes") && command.contains("## Known risks");
        let from_file = command.contains("--body-file");
        if !inline && !from_file {
            problems.push("Give the description with `--body` or `--body-file`.".to_owned());
        }
        if !from_file && !command.contains("- Closes #") && !command.contains("- Part of #") {
            problems.push("Link an issue: `- Closes #12` or `- Part of #12`.".to_owned());
        }
    }
    if problems.is_empty() {
        return Ok(());
    }
    Err(format!(
        "{}\n\n{}",
        problems.join("\n"),
        pull_request::FORMAT
    ))
}

#[cfg(test)]
mod tests {
    use super::{check_command, command};

    const GOOD: &str = r"gh pr create --assignee @me --milestone 1 --title x --body '## Changes\n- a\n- Closes #1\n## Known risks\n- None'";

    #[test]
    fn reads_only_the_command() {
        let input = r#"{"transcript_path":"/.claude/x","tool_name":"Bash","tool_input":{"command":"echo \"a\" b","description":"c"}}"#;
        assert_eq!(command(input), r#"echo \"a\" b"#);
        assert_eq!(command("{}"), "");
    }

    #[test]
    fn allows_good_and_unrelated_commands() {
        for command in [
            GOOD,
            r#"gh pr create --assignee \"@me\" --milestone=\"1. A\" --body-file body.md"#,
            "gh pr view 1",
            "gh pr edit 1 --add-assignee @me",
        ] {
            assert_eq!(check_command(command), Ok(()), "{command}");
        }
    }

    #[test]
    fn blocks_missing_parts_and_attribution() {
        for command in [
            GOOD.replace("--assignee @me", ""),
            GOOD.replace("--milestone 1", ""),
            GOOD.replace("## Known risks", "## Testing"),
            GOOD.replace("- Closes #1", "- b"),
            GOOD.replace("- None", "- None\\nGenerated with a tool"),
            "gh pr create --fill --assignee @me --milestone 1".to_owned(),
            "gh pr edit 1 --body 'Co-authored-by: x'".to_owned(),
        ] {
            assert!(check_command(&command).is_err(), "{command}");
        }
    }
}
