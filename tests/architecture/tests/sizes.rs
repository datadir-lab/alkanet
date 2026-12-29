// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0052.

use architecture_tests::source::{files, read, root};
use std::fs;
use std::path::Path;

const AGENTS_LINES: usize = 40;
const GUIDE_LINES: usize = 150;
const CODE_LINES: usize = 400;
const CODE: [&str; 3] = ["sh", "py", "ps1"];

/// `"path": lines` pairs from `docs/guardrails/size-baseline.json`.
fn baseline() -> Vec<(String, usize)> {
    let file = read("docs/guardrails/size-baseline.json");
    let (_, listed) = file
        .split_once("\"files\":")
        .expect("ADR-0052: the baseline has no \"files\"");
    listed
        .split(',')
        .filter_map(|pair| pair.split_once(':'))
        .filter_map(|(path, lines)| {
            let path = path.trim().trim_start_matches('{').trim().trim_matches('"');
            let lines = lines.trim().trim_end_matches('}').trim().parse().ok()?;
            Some((path.to_owned(), lines))
        })
        .collect()
}

/// Scripts below `directory`, including `.github`, as (path, lines).
fn scripts(directory: &Path, found: &mut Vec<(String, usize)>) {
    for entry in fs::read_dir(directory).expect("readable directory") {
        let path = entry.expect("readable entry").path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let hidden = name.starts_with('.') && name != ".github";
        if path.is_dir() && !hidden && name != "target" {
            scripts(&path, found);
        } else if path
            .extension()
            .is_some_and(|end| CODE.iter().any(|code| end == *code))
        {
            let lines = fs::read_to_string(&path).map_or(0, |text| text.lines().count());
            let relative = path.strip_prefix(root()).unwrap_or(&path);
            found.push((relative.display().to_string().replace('\\', "/"), lines));
        }
    }
}

#[test]
fn guides_stay_short() {
    let lines = read("AGENTS.md").lines().count();
    assert!(
        lines <= AGENTS_LINES,
        "ADR-0052: AGENTS.md has {lines} lines, limit {AGENTS_LINES}"
    );
    for (path, content) in files("docs/guardrails", ".md") {
        let lines = content.lines().count();
        assert!(
            lines <= GUIDE_LINES,
            "ADR-0052: {path} has {lines} lines, limit {GUIDE_LINES}"
        );
    }
}

#[test]
fn scripts_stay_small() {
    let baseline = baseline();
    let mut found = Vec::new();
    scripts(&root(), &mut found);
    assert!(!found.is_empty(), "ADR-0052: no scripts found");
    for (path, lines) in &found {
        let limit = baseline
            .iter()
            .find(|(known, _)| path.ends_with(known.as_str()))
            .map_or(CODE_LINES, |(_, lines)| *lines);
        assert!(
            *lines <= limit,
            "ADR-0052: {path} has {lines} lines, limit {limit}. Split it."
        );
    }
    for (path, lines) in &baseline {
        let now = fs::read_to_string(root().join(path)).map_or(0, |text| text.lines().count());
        assert!(
            now > CODE_LINES,
            "ADR-0052: {path} fits now ({now} of {lines} lines). Remove it from size-baseline.json."
        );
    }
}
