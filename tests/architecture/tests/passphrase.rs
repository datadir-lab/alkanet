// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0059.

use architecture_tests::boundary::missing_tests;
use architecture_tests::source::files;

#[test]
fn attacks_with_an_old_passphrase_are_tested() {
    let sources = [
        files("src/crypto/adapters/vault", ".rs"),
        files("src/messaging/adapters/disk", ".rs"),
        files("src/apps/desktop/tests", ".rs"),
    ];
    let required = [
        "a_new_passphrase_brings_new_keys_and_keeps_the_old_ones_until_the_end",
        "an_old_key_file_opens_nothing_after_a_new_passphrase",
        "a_power_failure_during_a_change_keeps_everything_under_one_passphrase",
        "a_wrong_or_short_passphrase_writes_nothing",
        "a_full_disk_keeps_the_old_passphrase_and_no_copy",
        "a_new_passphrase_is_checked_before_anything_is_written",
    ];
    let missing = missing_tests(&sources.concat(), &required);
    assert!(missing.is_empty(), "ADR-0059: {missing:?} are missing");
}
