// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0002, ADR-0003, ADR-0005, ADR-0010, ADR-0033, ADR-0060 and ADR-0074.

use architecture_tests::boundary::missing_tests;
use architecture_tests::plugin::is_permissive;
use architecture_tests::source::{files, read};
use architecture_tests::workflow::{commands_outside_the_gate, unlocked_actions};

const LICENCE_NOTICE: &str = "\
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md
";

#[test]
fn hooks_and_ci_use_the_gate() {
    let commit = read("xtask/hooks/pre-commit");
    let message = read("xtask/hooks/commit-msg");
    let push = read("xtask/hooks/pre-push");
    let ci = read(".github/workflows/ci.yml");
    for (file, command) in [
        (&message, "cargo xtask commit-msg"),
        (&commit, "cargo xtask gate commit"),
        (&push, "cargo xtask gate push"),
        (&ci, "cargo xtask gate checks"),
        (&ci, "cargo xtask gate policy"),
    ] {
        assert!(file.contains(command), "ADR-0002: missing `{command}`");
    }
    let installer = read("xtask/src/hooks/mod.rs");
    for name in ["pre-commit", "commit-msg", "pre-push"] {
        assert!(
            installer.contains(&format!("include_str!(\"../../hooks/{name}\")")),
            "ADR-0002: `cargo xtask hooks` does not install xtask/hooks/{name}"
        );
    }
    let mut sources = files(".github/workflows", ".yml");
    sources.extend(files("xtask/hooks", ""));
    for (path, source) in sources {
        let outside = commands_outside_the_gate(&source);
        assert!(outside.is_empty(), "ADR-0002: {path} runs {outside:?}");
    }
}

#[test]
fn slow_checks_are_stopped_and_pointed_out() {
    let ci = read(".github/workflows/ci.yml");
    let limits = ci
        .lines()
        .filter_map(|line| line.trim().strip_prefix("timeout-minutes: "));
    let limits: Vec<u32> = limits.map(|limit| limit.parse().unwrap()).collect();
    let jobs = ci
        .lines()
        .filter(|line| line.trim().starts_with("runs-on:"));
    assert_eq!(
        limits.len(),
        jobs.count(),
        "ADR-0033: a job in CI has no time limit"
    );
    assert!(
        limits.iter().all(|limit| *limit <= 15),
        "ADR-0033: CI may take too long"
    );
    let required = [
        "a_slow_gate_is_pointed_out",
        "a_change_selects_everything_that_uses_it",
        "an_unclear_change_selects_everything",
        "programs_that_tests_start_by_name_are_found",
    ];
    let missing = missing_tests(&files("xtask/src", ".rs"), &required);
    assert!(missing.is_empty(), "ADR-0033: xtask lacks {missing:?}");
}

#[test]
fn hung_test_programs_are_stopped_and_named() {
    let gate = [
        "a_hung_program_is_stopped_and_named",
        "what_a_hung_program_printed_is_kept",
    ];
    let missing = missing_tests(&files("xtask/src", ".rs"), &gate);
    assert!(missing.is_empty(), "ADR-0060: xtask lacks {missing:?}");
    let relay = ["a_silent_client_does_not_block_the_relay"];
    let missing = missing_tests(&files("src/apps/desktop/tests", ".rs"), &relay);
    assert!(
        missing.is_empty(),
        "ADR-0060: the desktop tests lack {missing:?}"
    );
}

#[test]
fn push_runs_the_fast_checks_and_ci_runs_all() {
    let steps = read("xtask/src/gate/steps.rs");
    let (_, push) = steps
        .split_once("const PUSH: &[Step] = &[")
        .expect("ADR-0074: the gate has no list of push steps");
    let (push, _) = push.split_once("];").expect("ADR-0074: the push list ends");
    for moved in ["Step::Build", "Step::Vulnerabilities"] {
        assert!(!push.contains(moved), "ADR-0074: push runs {moved}");
    }
    for kept in ["Step::Secrets", "Step::Format", "Step::Lint", "Step::Test"] {
        assert!(push.contains(kept), "ADR-0074: push lacks {kept}");
    }
    assert!(
        steps.contains("\"push\" => Some(PUSH.to_vec())"),
        "ADR-0074: `gate push` does not use the push list"
    );
    let ci = read(".github/workflows/ci.yml");
    for gate in ["checks", "policy"] {
        let command = format!("cargo xtask gate {gate}");
        assert!(ci.contains(&command), "ADR-0074: CI lacks `{command}`");
    }
    let required = [
        "push_steps_all_run_in_ci",
        "lint_of_some_crates_keeps_the_flags",
        "only_a_pass_is_remembered_and_then_skipped",
        "any_change_runs_the_step_again",
        "ci_ignores_the_record",
        "local_runs_get_fixed_workers_and_ci_keeps_its_own",
    ];
    let missing = missing_tests(&files("xtask/src", ".rs"), &required);
    assert!(missing.is_empty(), "ADR-0074: xtask lacks {missing:?}");
}

#[test]
fn every_crate_uses_the_project_licence() {
    assert!(
        read("LICENSE").contains("GNU AFFERO GENERAL PUBLIC LICENSE"),
        "ADR-0003: LICENSE is not the AGPL"
    );
    let workspace = read("Cargo.toml");
    assert!(
        workspace.contains("license = \"AGPL-3.0-or-later\""),
        "ADR-0003: wrong workspace licence"
    );
    for (path, manifest) in files(".", "Cargo.toml") {
        assert!(
            manifest.contains("[workspace.package]")
                || manifest.contains("license.workspace = true"),
            "ADR-0003: {path} does not inherit the workspace licence"
        );
    }
}

#[test]
fn licence_permissions_are_published() {
    let permissions = read("LICENSE-EXCEPTIONS.md");
    for heading in ["## 1. App stores", "## 2. Plugins"] {
        assert!(
            permissions.contains(heading),
            "ADR-0010: missing `{heading}`"
        );
    }
    for file in ["README.md", "CONTRIBUTING.md"] {
        let links = read(file).contains("(LICENSE-EXCEPTIONS.md)");
        assert!(links, "ADR-0010: {file} does not link the permissions");
    }
    let certificate = read("DCO");
    assert!(
        certificate.contains("Developer Certificate of Origin"),
        "ADR-0010: DCO"
    );
}

#[test]
fn every_source_file_states_its_licence() {
    for (path, source) in files(".", ".rs") {
        // ADR-0020 checks what plugin authors build on.
        assert!(
            is_permissive(&path) || source.starts_with(LICENCE_NOTICE),
            "ADR-0010: {path} must start with:\n{LICENCE_NOTICE}"
        );
    }
}

#[test]
fn workflow_actions_are_locked() {
    let lockfile = read(".github/workflows/actions.lock");
    for (path, workflow) in files(".github/workflows", ".yml") {
        let name = path.rsplit('/').next().unwrap_or_default();
        let unlocked = unlocked_actions(name, &workflow, &lockfile);
        assert!(
            unlocked.is_empty(),
            "ADR-0005: {path} uses {unlocked:?} without a lock. Run `gh actions-lock`."
        );
    }
}
