// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0053.

use architecture_tests::source::read;

#[test]
fn the_toolchain_is_pinned() {
    let pin = read("rust-toolchain.toml");
    let channel = pin
        .lines()
        .find_map(|line| line.strip_prefix("channel = \""))
        .and_then(|rest| rest.strip_suffix('"'))
        .expect("ADR-0053: rust-toolchain.toml has no channel");
    let parts: Vec<&str> = channel.split('.').collect();
    assert!(
        parts.len() == 3 && parts.iter().all(|part| part.parse::<u32>().is_ok()),
        "ADR-0053: rust-toolchain.toml pins `{channel}`, not an exact version"
    );
    for component in ["clippy", "rustfmt"] {
        assert!(
            pin.contains(&format!("\"{component}\"")),
            "ADR-0053: the pin lacks {component}"
        );
    }
    assert!(
        read("xtask/src/gate/steps.rs").contains("&[&[\"cargo\", \"xtask\", \"toolchain\"]]"),
        "ADR-0053: the gate does not check the toolchain"
    );
    for workflow in [
        ".github/workflows/ci.yml",
        ".github/workflows/pull-request.yml",
    ] {
        assert!(
            read(workflow).contains("run: rustup toolchain install"),
            "ADR-0053: {workflow} does not install the pin"
        );
    }
}
