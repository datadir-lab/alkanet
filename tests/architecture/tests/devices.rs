// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The test bed puts devices into an account without linking, which is a way in without the six digits. Only
//! the tests of the messaging core may turn it on, so that no release offers it (spec about several devices,
//! section 11).

use architecture_tests::source::files;

const FEATURE: &str = "test-bed-devices";

#[test]
fn only_the_tests_of_the_messaging_core_put_devices_into_an_account() {
    let mut found = false;
    for (path, manifest) in files(".", "Cargo.toml") {
        if path.ends_with("src/messaging/core/Cargo.toml") {
            found = true;
            let (before, _) = manifest
                .split_once("[dev-dependencies]")
                .unwrap_or((&manifest, ""));
            let default = before
                .lines()
                .filter(|line| line.trim_start().starts_with("default"));
            assert!(
                default
                    .chain(before.lines().filter(|line| line.contains("features =")))
                    .all(|line| !line.contains(FEATURE)),
                "{path}: only the dev-dependencies may turn on {FEATURE}"
            );
            continue;
        }
        assert!(
            !manifest.contains(FEATURE),
            "{path} must not turn on {FEATURE}"
        );
    }
    assert!(found, "the messaging core defines {FEATURE}");
}
