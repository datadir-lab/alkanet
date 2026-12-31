// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Finds code that the compiler does not check, and checks that each use gives its reasons (ADR-0059).

/// The keyword, written in two parts so that this file does not find itself.
pub const KEYWORD: &str = concat!("uns", "afe");

/// What must stand directly above the safety comment of each use.
const ALLOW: &str = concat!("#[allow(uns", "afe_code, reason = \"");

/// Whether a source has the keyword as a word of its own, in code or in a comment.
#[must_use]
pub fn uses(source: &str) -> bool {
    source.lines().any(|line| has_word(line, KEYWORD))
}

/// The line numbers, from 1, of uses that lack a `// SAFETY:` comment directly above, or above that an `allow` with
/// a reason.
#[must_use]
pub fn unexplained(source: &str) -> Vec<usize> {
    let lines: Vec<&str> = source.lines().map(str::trim).collect();
    let is_comment = |line: &str| line.starts_with("//");
    let mut found = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        if is_comment(line) || !has_word(line, KEYWORD) {
            continue;
        }
        let top = lines[..at]
            .iter()
            .rposition(|line| !is_comment(line))
            .map_or(0, |above| above + 1);
        let explained = top < at
            && lines[top].starts_with("// SAFETY:")
            && top > 0
            && lines[top - 1].starts_with(ALLOW);
        if !explained {
            found.push(at + 1);
        }
    }
    found
}

fn has_word(line: &str, word: &str) -> bool {
    let part = |c: char| c.is_alphanumeric() || c == '_';
    line.match_indices(word).any(|(at, _)| {
        let before = line[..at].chars().next_back().is_none_or(|c| !part(c));
        let after = line[at + word.len()..]
            .chars()
            .next()
            .is_none_or(|c| !part(c));
        before && after
    })
}

#[cfg(test)]
mod tests {
    use super::{ALLOW, KEYWORD, unexplained, uses};

    #[test]
    fn finds_the_keyword_only_as_a_word() {
        assert!(uses(&format!("let x = {KEYWORD} {{ f() }};")));
        assert!(uses(&format!("// {KEYWORD} here")));
        assert!(!uses(&format!("{KEYWORD}_code = \"deny\"")));
        assert!(!uses("nothing"));
    }

    #[test]
    fn every_use_needs_a_reason_and_a_safety_comment() {
        let call = format!("let x = {KEYWORD} {{ f() }};");
        let good = format!("{ALLOW}a call\")]\n// SAFETY: f is fine.\n// More.\n{call}");
        assert_eq!(unexplained(&good), [0_usize; 0]);
        let no_comment = format!("{ALLOW}a call\")]\n{call}");
        assert_eq!(unexplained(&no_comment), [2]);
        let no_allow = format!("fn g() {{}}\n// SAFETY: f is fine.\n{call}");
        assert_eq!(unexplained(&no_allow), [3]);
        let other_comment = format!("{ALLOW}a call\")]\n// f is fine.\n{call}");
        assert_eq!(unexplained(&other_comment), [3]);
        assert_eq!(unexplained(&call), [1]);
    }
}
