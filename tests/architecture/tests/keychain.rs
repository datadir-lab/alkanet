// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0070.

use architecture_tests::boundary::missing_tests;
use architecture_tests::slice::dependencies;
use architecture_tests::source::{crates, files};

/// The crates that reach the keychain of a system.
const KEYCHAIN_CRATES: [&str; 4] = [
    "keyring-core",
    "apple-native-keyring-store",
    "windows-native-keyring-store",
    "dbus-secret-service-keyring-store",
];

#[test]
fn only_the_keychain_adapter_reaches_the_keychain() {
    for (folder, manifest) in crates() {
        for dependency in dependencies(&manifest) {
            let is_keychain =
                KEYCHAIN_CRATES.contains(&dependency.as_str()) || dependency.contains("keyring");
            assert!(
                !is_keychain || folder == "crypto/adapters/keychain",
                "ADR-0070: src/{folder} must use `src/crypto/adapters/keychain` instead of {dependency}"
            );
            assert!(
                dependency != "alkanet-crypto-keychain" || folder == "apps/desktop",
                "ADR-0070: only the desktop app may use the keychain, not src/{folder}"
            );
        }
    }
}

#[test]
fn attacks_with_the_keychain_are_tested() {
    let sources = [
        files("src/crypto/adapters/vault", ".rs"),
        files("src/crypto/adapters/keychain", ".rs"),
        files("src/messaging/adapters/disk", ".rs"),
        files("src/apps/desktop/tests", ".rs"),
    ];
    let required = [
        "a_slot_opens_the_same_drawers_as_the_passphrase",
        "a_wrong_key_another_file_or_a_damaged_slot_open_nothing",
        "a_slot_from_before_a_passphrase_change_opens_nothing",
        "a_refused_access_says_nothing_about_the_entry",
        "an_interrupted_write_leaves_the_old_or_the_new_slot",
        "the_switch_warns_and_needs_the_passphrase",
        "a_broken_slot_asks_for_the_passphrase_with_a_note",
        "a_locked_app_never_reads_the_keychain",
    ];
    let missing = missing_tests(&sources.concat(), &required);
    assert!(missing.is_empty(), "ADR-0070: {missing:?} are missing");
}
