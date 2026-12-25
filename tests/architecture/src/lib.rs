//! Scanners used by the architecture tests. Each one has a test proving that it can fail.

use std::fs;
use std::path::{Path, PathBuf};

/// The repository root.
#[must_use]
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Reads a file below the repository root.
///
/// # Panics
/// If the file cannot be read.
#[must_use]
pub fn read(path: &str) -> String {
    let path = root().join(path);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// Finds files below `directory` whose name ends with `suffix`, as (path, content).
///
/// # Panics
/// If nothing matches, so that a moved folder cannot turn a check into a no-op.
#[must_use]
pub fn files(directory: &str, suffix: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    collect(&root().join(directory), suffix, &mut found);
    assert!(!found.is_empty(), "no *{suffix} files in {directory}");
    found.sort();
    found
}

fn collect(directory: &Path, suffix: &str, found: &mut Vec<(String, String)>) {
    let entries =
        fs::read_dir(directory).unwrap_or_else(|error| panic!("{}: {error}", directory.display()));
    for entry in entries {
        let path = entry.expect("readable directory entry").path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if path.is_dir() {
            if name != "target" && !name.starts_with('.') {
                collect(&path, suffix, found);
            }
        } else if name.ends_with(suffix) {
            let content = fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
            found.push((path.display().to_string(), content));
        }
    }
}

/// One architecture decision record.
#[derive(Debug, PartialEq, Eq)]
pub struct Adr {
    /// For example `ADR-0001`.
    pub id: String,
    pub accepted: bool,
    pub review_only: bool,
    /// Names of the tests that enforce it.
    pub tests: Vec<String>,
}

/// Reads the ID, status and enforcing tests of an ADR.
///
/// # Errors
/// If the number, status or enforcement line is missing.
pub fn parse_adr(file_name: &str, content: &str) -> Result<Adr, String> {
    let number = file_name
        .get(..4)
        .filter(|number| number.chars().all(|digit| digit.is_ascii_digit()))
        .ok_or_else(|| format!("{file_name}: name must start with four digits"))?;
    let field = |name: &str| {
        content
            .lines()
            .find_map(|line| line.strip_prefix(&format!("- **{name}:** ")))
            .ok_or_else(|| format!("{file_name}: missing \"{name}\""))
    };
    let enforced = field("Enforced by")?;
    Ok(Adr {
        id: format!("ADR-{number}"),
        accepted: field("Status")?.starts_with("Accepted"),
        review_only: enforced.starts_with("review only"),
        tests: enforced
            .split('`')
            .skip(1)
            .step_by(2)
            .map(str::to_owned)
            .collect(),
    })
}

/// Whether `source` contains a test with this name that is not ignored.
#[must_use]
pub fn defines_test(source: &str, name: &str) -> bool {
    let lines: Vec<&str> = source.lines().map(str::trim).collect();
    lines
        .windows(2)
        .any(|pair| pair[0] == "#[test]" && pair[1].starts_with(&format!("fn {name}(")))
}

/// All `ADR-NNNN` references in a text.
#[must_use]
pub fn cited_adrs(text: &str) -> Vec<String> {
    text.match_indices("ADR-")
        .filter_map(|(start, _)| text.get(start..start + 8))
        .filter(|id| id[4..].chars().all(|digit| digit.is_ascii_digit()))
        .map(str::to_owned)
        .collect()
}

/// Actions in a workflow that are not pinned to a full commit hash.
#[must_use]
pub fn unpinned_actions(workflow: &str) -> Vec<String> {
    workflow
        .lines()
        .filter_map(|line| line.trim().trim_start_matches("- ").strip_prefix("uses:"))
        .map(str::trim)
        .filter(|action| !action.starts_with("./"))
        .filter(|action| {
            let reference = action
                .split_once('@')
                .map_or("", |(_, reference)| reference);
            let hash = reference.split_whitespace().next().unwrap_or_default();
            hash.len() != 40 || !hash.chars().all(|digit| digit.is_ascii_hexdigit())
        })
        .map(str::to_owned)
        .collect()
}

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

#[cfg(test)]
mod tests {
    use super::*;

    const HASH: &str = "3d3c42e5aac5ba805825da76410c181273ba90b1";

    #[test]
    fn parses_an_adr() {
        let content = "# T\n\n- **Status:** Accepted\n- **Enforced by:** `one`, `two`\n";
        let adr = parse_adr("0007-title.md", content).unwrap();
        assert_eq!(adr.id, "ADR-0007");
        assert!(adr.accepted && !adr.review_only);
        assert_eq!(adr.tests, ["one", "two"]);
    }

    #[test]
    fn rejects_an_incomplete_adr() {
        assert!(parse_adr("0007-title.md", "- **Status:** Accepted\n").is_err());
        assert!(parse_adr("title.md", "").is_err());
    }

    #[test]
    fn finds_only_real_tests() {
        assert!(defines_test("#[test]\nfn works() {", "works"));
        assert!(!defines_test("fn works() {", "works"));
        assert!(!defines_test("#[test]\n#[ignore]\nfn works() {", "works"));
        assert!(!defines_test("#[test]\nfn works_too() {", "works"));
    }

    #[test]
    fn finds_citations() {
        assert_eq!(
            cited_adrs("see ADR-0001, ADR-12 and ADR-0002."),
            ["ADR-0001", "ADR-0002"]
        );
    }

    #[test]
    fn detects_unpinned_actions() {
        let pinned = format!("- uses: actions/checkout@{HASH} # v7\n- uses: ./local");
        assert!(unpinned_actions(&pinned).is_empty());
        for action in ["a/b@v7", "a/b", "a/b@3d3c42e", "a/b@main # pinned"] {
            assert_eq!(unpinned_actions(&format!("  - uses: {action}")), [action]);
        }
    }

    #[test]
    fn detects_commands_outside_the_gate() {
        assert!(commands_outside_the_gate("  run: cargo xtask gate push").is_empty());
        assert_eq!(
            commands_outside_the_gate("- run: cargo test"),
            ["cargo test"]
        );
        assert_eq!(
            commands_outside_the_gate("  run: |\n    cargo clippy"),
            ["cargo clippy"]
        );
    }

    #[test]
    #[should_panic(expected = "no *.nothing files")]
    fn an_empty_search_fails() {
        let _ = files("docs", ".nothing");
    }
}
