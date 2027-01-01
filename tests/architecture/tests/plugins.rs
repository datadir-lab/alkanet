// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0019, ADR-0020 and ADR-0029.

use architecture_tests::adr::defines_test;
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

#[test]
fn only_the_pinned_tor_is_started() {
    let launcher = "src/routes/adapters/tor/src/own.rs";
    // Starts only the app itself, to decode a picture.
    let helper = "src/pictures/adapters/helper/src/lib.rs";
    let starter = "src/pictures/adapters/helper/src/running.rs";
    let user = "src/apps/desktop/src/pictures.rs";
    for (path, source) in files("src", ".rs") {
        let starts = source.contains("Command::new(");
        let is_test = path.contains("/tests/");
        assert!(
            !starts || is_test || path == launcher || path == starter,
            "ADR-0029: {path} must not start other programs"
        );
        assert!(
            is_test || !source.contains("Helper::new("),
            "ADR-0029: {path} could start any program. Use `Helper::own`"
        );
        assert!(
            is_test || path == user || !source.contains("Helper::own("),
            "ADR-0029: only {user} starts the app again"
        );
    }
    assert!(
        read(helper).contains("let this = std::env::current_exe()?;")
            && read(helper).contains("Ok(Self::new(this, [argument.into()], patience))")
            && read(user).contains("Helper::own(decoding::ARGUMENT, "),
        "ADR-0029: the app starts only itself, with one fixed argument"
    );
    let launcher = read(launcher);
    assert!(
        launcher.contains("if !(self.own.is_genuine)(&self.own.folder)"),
        "ADR-0029: the program is checked before each start"
    );
    for app in ["cli", "desktop"] {
        let route = read(&format!("src/apps/{app}/src/route.rs"));
        assert!(
            route.contains("holds_exactly(folder, &pinned(), sha256)")
                && route.contains("more: Vec::new()"),
            "ADR-0029: src/apps/{app} starts Tor only as it was pinned"
        );
    }
}

#[test]
fn the_pinned_tor_is_compared_with_the_signed_list() {
    let steps = read("xtask/src/gate/steps.rs");
    let policy = steps.split("const POLICY").nth(1).unwrap_or_default();
    assert!(
        policy.contains("Step::TorRelease") && steps.contains("\"tor-release\""),
        "ADR-0029: the gate compares our hashes with those that the Tor Project signed"
    );
    let release = read("xtask/src/tor/release.rs");
    for test in ["only_the_right_key_counts", "every_line_has_to_be_signed"] {
        assert!(defines_test(&release, test), "ADR-0029: {test} is missing");
    }
    // An archive that we download, but whose program the app refuses, would only be noticed by people.
    let accepted = read("src/routes/adapters/tor/programs.sha256");
    for line in read("plugins/tor/tor.sha256").lines() {
        let system = line.split("tor-expert-bundle-").nth(1).unwrap_or_default();
        let system = system.rsplit_once('-').unwrap_or_default().0;
        assert!(
            !system.is_empty() && accepted.contains(&format!("  {system}/tor")),
            "ADR-0029: the app accepts no program for `{line}`"
        );
    }
}
