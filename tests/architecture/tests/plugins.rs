// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0019 and ADR-0020.

use architecture_tests::plugin::{PERMISSIVE_NOTICE, is_permissive, problems, uses_a_plugin};
use architecture_tests::source::{crates, files, read};

#[test]
fn plugins_are_isolated() {
    for (folder, manifest) in crates() {
        assert!(
            !uses_a_plugin(&manifest),
            "ADR-0019: src/{folder} must not depend on a plugin, because plugins can be removed"
        );
    }
    for (path, manifest) in files(".", "Cargo.toml") {
        let Some(rest) = path.strip_prefix("plugins/") else {
            continue;
        };
        let folder = rest.split('/').next().unwrap_or_default();
        let problems = problems(folder, &manifest);
        assert!(problems.is_empty(), "ADR-0019: {path} {problems:?}");
    }
}

#[test]
fn only_plugin_tools_are_permissive() {
    for (path, source) in files(".", ".rs") {
        let permissive = source.starts_with(PERMISSIVE_NOTICE);
        assert_eq!(
            permissive,
            is_permissive(&path),
            "ADR-0020: only the plugin SDK, test kit and template use `MIT OR Apache-2.0`: {path}"
        );
    }
    let root = read("Cargo.toml");
    assert!(
        root.contains("license = \"AGPL-3.0-or-later\""),
        "ADR-0020: the app stays AGPL"
    );
}
