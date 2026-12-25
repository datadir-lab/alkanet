// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Reads architecture decision records and the tests that cite them.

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

#[cfg(test)]
mod tests {
    use super::{cited_adrs, defines_test, parse_adr};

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
}
