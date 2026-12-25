// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Checks hooks and GitHub workflows.

/// Commands in a hook or workflow file that run Cargo without going through `cargo xtask`.
#[must_use]
pub fn commands_outside_the_gate(file: &str) -> Vec<String> {
    file.lines()
        .map(|line| line.trim().trim_start_matches("- "))
        .map(|line| line.strip_prefix("run:").unwrap_or(line).trim())
        .filter(|line| line.starts_with("cargo ") && !line.starts_with("cargo xtask "))
        .map(str::to_owned)
        .collect()
}

/// Actions that a workflow uses but the lockfile does not list for it with a full commit.
#[must_use]
pub fn unlocked_actions(name: &str, workflow: &str, lockfile: &str) -> Vec<String> {
    let listed = section(lockfile, &format!("'.github/workflows/{name}':"));
    workflow
        .lines()
        .filter_map(|line| line.trim().trim_start_matches("- ").strip_prefix("uses:"))
        .map(str::trim)
        .filter(|action| !action.starts_with("./"))
        .filter(|action| {
            let commit = section(lockfile, &format!("'{action}':"))
                .iter()
                .find_map(|line| line.strip_prefix("commit: 'sha1-")?.strip_suffix('\''))
                .unwrap_or_default();
            !listed.contains(&format!("- '{action}'").as_str())
                || commit.len() != 40
                || !commit.chars().all(|digit| digit.is_ascii_hexdigit())
        })
        .map(str::to_owned)
        .collect()
}

/// The trimmed lines indented below `heading`.
fn section<'a>(text: &'a str, heading: &str) -> Vec<&'a str> {
    let indent = |line: &str| line.len() - line.trim_start().len();
    let mut lines = text.lines().skip_while(|line| line.trim() != heading);
    let Some(first) = lines.next() else {
        return Vec::new();
    };
    lines
        .take_while(|line| indent(line) > indent(first))
        .map(str::trim)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{commands_outside_the_gate, unlocked_actions};

    const LOCKFILE: &str = "\
workflows:
    '.github/workflows/ci.yml':
        - 'a/b@v1.0.0'
        - 'a/short@v1.0.0'
dependencies:
    'a/b@v1.0.0':
        commit: 'sha1-3d3c42e5aac5ba805825da76410c181273ba90b1'
    'a/short@v1.0.0':
        commit: 'sha1-3d3c42e'
";

    #[test]
    fn accepts_locked_and_local_actions() {
        let workflow = "- uses: a/b@v1.0.0\n- uses: ./local";
        assert_eq!(unlocked_actions("ci.yml", workflow, LOCKFILE), [""; 0]);
    }

    #[test]
    fn detects_unlocked_actions() {
        for action in ["a/b@v2.0.0", "a/other@v1.0.0", "a/short@v1.0.0"] {
            let workflow = format!("  - uses: {action}");
            assert_eq!(unlocked_actions("ci.yml", &workflow, LOCKFILE), [action]);
        }
        let other_workflow = unlocked_actions("other.yml", "uses: a/b@v1.0.0", LOCKFILE);
        assert_eq!(other_workflow, ["a/b@v1.0.0"]);
    }

    #[test]
    fn detects_commands_outside_the_gate() {
        assert_eq!(
            commands_outside_the_gate("run: cargo xtask gate push"),
            [""; 0]
        );
        assert_eq!(
            commands_outside_the_gate("- run: cargo test"),
            ["cargo test"]
        );
        assert_eq!(
            commands_outside_the_gate("  run: |\n    cargo clippy"),
            ["cargo clippy"]
        );
    }
}
