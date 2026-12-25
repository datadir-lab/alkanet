//! Enforces ADR-0002, ADR-0003 and ADR-0005.

use architecture_tests::source::{files, read};
use architecture_tests::workflow::{commands_outside_the_gate, unlocked_actions};

#[test]
fn hooks_and_ci_use_the_gate() {
    let hooks = read("lefthook.yml");
    let ci = read(".github/workflows/ci.yml");
    for (file, command) in [
        (&hooks, "cargo xtask commit-msg"),
        (&hooks, "cargo xtask gate commit"),
        (&hooks, "cargo xtask gate push"),
        (&ci, "cargo xtask gate checks"),
        (&ci, "cargo xtask gate policy"),
    ] {
        assert!(file.contains(command), "ADR-0002: missing `{command}`");
    }
    let mut sources = files(".github/workflows", ".yml");
    sources.push(("lefthook.yml".to_owned(), hooks));
    for (path, source) in sources {
        let outside = commands_outside_the_gate(&source);
        assert!(outside.is_empty(), "ADR-0002: {path} runs {outside:?}");
    }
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
