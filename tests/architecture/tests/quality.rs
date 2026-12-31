// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0007, ADR-0008, ADR-0009, ADR-0015 and ADR-0017.

use architecture_tests::source::{files, read};

const MAX_LINES: usize = 300;

#[test]
fn source_files_stay_small() {
    for (path, content) in files(".", ".rs") {
        let lines = content.lines().count();
        assert!(
            lines <= MAX_LINES,
            "ADR-0007: {path} has {lines} lines, limit {MAX_LINES}"
        );
    }
}

#[test]
fn complexity_limits_are_enabled() {
    let workspace = read("Cargo.toml");
    for lint in [
        "pedantic = {",
        "cognitive_complexity = ",
        "too_many_lines = ",
    ] {
        assert!(workspace.contains(lint), "ADR-0007: missing lint `{lint}`");
    }
    let limits = read("clippy.toml");
    for limit in [
        "cognitive-complexity-threshold = 10",
        "too-many-lines-threshold = 50",
        "too-many-arguments-threshold = 5",
    ] {
        assert!(limits.contains(limit), "ADR-0007: missing limit `{limit}`");
    }
    for (path, manifest) in files(".", "Cargo.toml") {
        let inherits = manifest.contains("[lints]\nworkspace = true");
        // The cage copies the lints instead, see `the_cage_keeps_every_lint` (ADR-0057).
        let cage = path == "src/pictures/adapters/cage/Cargo.toml";
        assert!(
            inherits || cage || manifest.contains("[workspace.lints.clippy]"),
            "ADR-0007: {path} does not inherit the lints"
        );
    }
}

#[test]
fn dependencies_are_listed_and_scanned() {
    let steps = read("xtask/src/gate/steps.rs");
    for tool in ["\"cargo-deny\"", "\"syft\"", "\"grype\""] {
        assert!(
            steps.contains(tool),
            "ADR-0008: the gate does not run {tool}"
        );
    }
    let ci = read(".github/workflows/ci.yml");
    for part in ["schedule:", "target/sbom/alkanet.cdx.json"] {
        assert!(ci.contains(part), "ADR-0008: ci.yml is missing `{part}`");
    }
}

#[test]
fn pull_requests_carry_a_milestone() {
    let workflow = read(".github/workflows/pull-request.yml");
    for part in ["PR_MILESTONE:", " milestoned, demilestoned,"] {
        assert!(workflow.contains(part), "ADR-0015: CI is missing `{part}`");
    }
    let guide = read("CONTRIBUTING.md");
    assert!(
        guide.contains("--milestone \""),
        "ADR-0015: CONTRIBUTING.md"
    );
}

#[test]
fn pull_requests_follow_one_format() {
    let template = read(".github/pull_request_template.md");
    let headings: Vec<&str> = template
        .lines()
        .filter(|line| line.starts_with('#'))
        .collect();
    assert_eq!(
        headings,
        ["## Changes", "## Known risks"],
        "ADR-0009: template"
    );
    let workflow = read(".github/workflows/pull-request.yml");
    for command in ["run: cargo xtask check-pr", "run: cargo xtask sync-issues"] {
        assert!(
            workflow.contains(command),
            "ADR-0009: CI is missing `{command}`"
        );
    }
    let settings = read(".claude/settings.json");
    for part in ["\"commit\": \"\"", "\"pr\": \"\"", "cargo xtask guard-pr"] {
        assert!(
            settings.contains(part),
            "ADR-0009: agent settings are missing `{part}`"
        );
    }
}

#[test]
fn tests_wait_for_conditions() {
    // Written in two parts, so that this file does not find itself.
    let sleep = concat!("sle", "ep(");
    for (path, content) in files(".", ".rs") {
        let is_test = path.contains("/tests/") || path.starts_with("tests/");
        assert!(
            !(is_test && content.contains(sleep)),
            "ADR-0017: {path} waits a fixed time. Wait for a condition instead, for example with \
             `World::run_until` or `Program::wait_for`"
        );
    }
}
