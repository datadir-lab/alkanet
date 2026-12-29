// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0051.

use architecture_tests::source::{files, read, root};

#[test]
fn agent_setup_lives_in_the_repository() {
    assert_eq!(
        read("CLAUDE.md").trim(),
        "@AGENTS.md",
        "ADR-0051: CLAUDE.md must be exactly @AGENTS.md"
    );
    let settings = read(".claude/settings.json");
    assert!(
        settings.contains("\"rust-analyzer-lsp@claude-plugins-official\": true"),
        "ADR-0051: settings.json does not enable rust-analyzer-lsp"
    );
    for banned in [
        "extraKnownMarketplaces",
        "enableAllProjectMcpServers",
        "bypassPermissions",
    ] {
        assert!(
            !settings.contains(banned),
            "ADR-0051: settings.json has {banned}"
        );
    }
    let requires = read(".claude/requires.yaml");
    for program in ["cargo", "python3", "lefthook", "rust-analyzer"] {
        assert!(
            requires.contains(program),
            "ADR-0051: requires.yaml does not list {program}"
        );
    }
    assert!(
        read(".gitignore").contains(".claude/settings.local.json"),
        "ADR-0051: settings.local.json is not ignored"
    );
    assert!(
        read("xtask/src/gate/steps.rs").contains("\"scripts/guardrails/agent-config-check.py\""),
        "ADR-0051: the gate does not run the agent setup check"
    );
    assert!(
        read("scripts/guardrails/agent-config-check.py").contains("def check(root):"),
        "ADR-0051: the vendored checker is missing"
    );
}

#[test]
fn agents_md_routes_to_guides_that_exist() {
    let agents = read("AGENTS.md");
    let routes: Vec<&str> = agents
        .lines()
        .filter_map(|line| line.split("YOU MUST READ `").nth(1))
        .filter_map(|rest| rest.split('`').next())
        .collect();
    assert!(
        routes.len() >= 6,
        "ADR-0051: AGENTS.md routes to {routes:?}"
    );
    for route in &routes {
        assert!(
            root().join(route).is_file(),
            "ADR-0051: AGENTS.md routes to {route}, which does not exist"
        );
    }
    let guides = files("docs/guardrails", ".md");
    for (path, _) in guides
        .iter()
        .filter(|(path, _)| !path.ends_with("README.md"))
    {
        assert!(
            routes.contains(&path.as_str()),
            "ADR-0051: AGENTS.md does not route to {path}"
        );
    }
}
