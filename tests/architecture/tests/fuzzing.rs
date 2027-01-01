// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0064.

use architecture_tests::source::{files, read};
use std::path::Path;

/// Each file of the message format with a public `decode` has a fuzz target of the same name, which calls
/// a check of that name, and the stable test runs that check on every pull request.
#[test]
fn every_decoder_of_untrusted_bytes_is_fuzzed() {
    let checks = read("tests/fuzz/checks/src/lib.rs");
    let stable = read("tests/fuzz/checks/tests/decoders.rs");
    let mut decoders = 0;
    for (path, source) in files("src/envelope/core/src", ".rs") {
        if !source.contains("pub fn decode(") {
            continue;
        }
        decoders += 1;
        let name = Path::new(&path)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy();
        let call = format!("fuzz_checks::{name}(");
        let target = root_file(&format!("tests/fuzz/fuzz_targets/{name}.rs"));
        assert!(
            target.is_some_and(|target| target.contains(&call)),
            "ADR-0064: {path} decodes untrusted bytes, but tests/fuzz/fuzz_targets/{name}.rs does not call `{call}`"
        );
        assert!(
            checks.contains(&format!("pub fn {name}(bytes: &[u8])")),
            "ADR-0064: tests/fuzz/checks has no check `{name}` for {path}"
        );
        assert!(
            stable.contains(&format!("fuzz_checks::{name}")),
            "ADR-0064: the stable test does not run the check `{name}`"
        );
        assert!(
            seeds(&name) > 0,
            "ADR-0064: tests/fuzz/corpus/{name} has no seeds"
        );
    }
    assert!(
        decoders >= 2,
        "ADR-0064: found {decoders} decoders, expected envelopes and events"
    );
}

/// The fuzz workspace uses a dated nightly, kept out of the main workspace, which keeps the pin of ADR-0053.
#[test]
fn the_fuzz_nightly_is_dated() {
    let pin = read("tests/fuzz/rust-toolchain.toml");
    let channel = pin
        .lines()
        .find_map(|line| line.strip_prefix("channel = \""))
        .and_then(|rest| rest.strip_suffix('"'))
        .expect("ADR-0064: tests/fuzz/rust-toolchain.toml has no channel");
    let date: Vec<&str> = channel
        .strip_prefix("nightly-")
        .unwrap_or_default()
        .split('-')
        .collect();
    assert!(
        date.len() == 3
            && date
                .iter()
                .zip([4, 2, 2])
                .all(|(part, length)| part.len() == length && part.parse::<u32>().is_ok()),
        "ADR-0064: tests/fuzz pins `{channel}`, not a dated nightly such as nightly-2026-12-20"
    );
    let workspace = read("Cargo.toml");
    assert!(
        workspace.contains("exclude = [\"tests/fuzz\"]")
            && workspace.contains("\"tests/fuzz/checks\""),
        "ADR-0064: the main workspace must test tests/fuzz/checks and leave out the fuzz targets"
    );
    assert!(
        read("tests/fuzz/Cargo.toml").contains("[workspace]"),
        "ADR-0064: the fuzz targets need a workspace of their own"
    );
    assert!(
        read("xtask/src/main.rs").contains("[\"fuzz\", rest @ ..]"),
        "ADR-0064: `cargo xtask fuzz` is missing"
    );
}

fn root_file(path: &str) -> Option<String> {
    std::fs::read_to_string(architecture_tests::source::root().join(path)).ok()
}

/// The seed files of a target. They are bytes, not text.
fn seeds(target: &str) -> usize {
    let folder = architecture_tests::source::root().join(format!("tests/fuzz/corpus/{target}"));
    std::fs::read_dir(folder).map_or(0, Iterator::count)
}
