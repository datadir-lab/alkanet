// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Checks that every slice README has the same shape.

const SECTIONS: [&str; 4] = ["## Purpose", "## Public interface", "## Rules", "## Tests"];
const MAX_LINES: usize = 80;

/// Explains what is wrong with a slice README, if anything.
///
/// # Errors
/// If a section is missing, empty, extra or out of order, or the file is too long.
pub fn check(readme: &str) -> Result<(), String> {
    let headings: Vec<&str> = readme
        .lines()
        .filter(|line| line.starts_with('#'))
        .collect();
    let is_title = |line: &&str| line.starts_with("# ");
    if !headings.first().is_some_and(is_title) || headings[1..] != SECTIONS {
        return Err(format!("needs one title, then exactly {SECTIONS:?}"));
    }
    if readme.lines().count() > MAX_LINES {
        return Err(format!("is longer than {MAX_LINES} lines"));
    }
    let mut bodies = readme
        .split("\n#")
        .skip(1)
        .map(|part| part.split_once('\n'));
    if bodies.any(|part| part.is_none_or(|(_, body)| body.trim().is_empty())) {
        return Err("has an empty section".to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::check;

    const GOOD: &str =
        "# a\n\n## Purpose\n\nx\n\n## Public interface\n\nx\n\n## Rules\n\nx\n\n## Tests\n\nx\n";

    #[test]
    fn accepts_the_format() {
        assert_eq!(check(GOOD), Ok(()));
    }

    #[test]
    fn rejects_other_shapes() {
        for readme in [
            String::new(),
            GOOD.replace("# a\n", ""),
            GOOD.replace("## Rules", "## Notes"),
            GOOD.replace("## Rules\n\nx", "## Rules\n"),
            format!("{GOOD}\n## Extra\n\nx\n"),
            format!("{GOOD}{}", "x\n".repeat(80)),
        ] {
            assert!(check(&readme).is_err(), "{readme}");
        }
    }
}
