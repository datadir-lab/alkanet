// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0050.

use architecture_tests::boundary::missing_tests;
use architecture_tests::source::{files, read};

const TYPES: &str =
    "feat fix perf refactor docs test build ci chore revert style deps release ops content ux seo";

#[test]
fn commits_follow_the_shared_convention() {
    let vectors = read("docs/guardrails/commit-vectors.json");
    for section in ["\"commit\"", "\"pr_title\"", "\"main_commit\""] {
        assert!(
            vectors.contains(section),
            "ADR-0050: commit-vectors.json lacks {section}"
        );
    }
    let checker = read("xtask/src/policy/commit.rs");
    for kind in TYPES.split(' ') {
        assert!(
            checker.contains(&format!("\"{kind}\"")),
            "ADR-0050: the checker does not know the type {kind}"
        );
    }
    let missing = missing_tests(
        &files("xtask/src", ".rs"),
        &["commits_match_the_shared_vectors"],
    );
    assert!(missing.is_empty(), "ADR-0050: xtask lacks {missing:?}");
    assert!(
        read("xtask/hooks/commit-msg").contains("cargo xtask commit-msg \"$1\""),
        "ADR-0050: the commit hook does not check messages"
    );
    let ci = read(".github/workflows/ci.yml");
    for part in ["run: cargo xtask check-main", "PUSH_BEFORE:", "PUSH_AFTER:"] {
        assert!(ci.contains(part), "ADR-0050: ci.yml is missing `{part}`");
    }
    assert!(
        read("xtask/src/policy/pull_request.rs").contains("history::check_pull_request()"),
        "ADR-0050: check-pr does not check the commits"
    );
}

#[test]
fn the_guides_name_the_same_types() {
    let listed = TYPES.replace(' ', ", ");
    for guide in ["CONTRIBUTING.md", "docs/guardrails/workflow.md"] {
        assert!(
            read(guide).contains(&listed),
            "ADR-0050: {guide} does not list the types: {listed}"
        );
    }
}
