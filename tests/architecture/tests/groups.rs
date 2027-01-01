// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0056.

use architecture_tests::boundary::missing_tests;
use architecture_tests::slice::dependencies;
use architecture_tests::source::{crates, files, root};

/// Crates of group protocols that wait for the measurements.
const DEFERRED_CRATES: [&str; 4] = ["openmls", "mls-rs", "mls_rs", "p2panda"];

/// Parts of Signal's library that run sender keys.
const SENDER_KEYS: [&str; 4] = [
    "group_encrypt",
    "group_decrypt",
    "SenderKeyDistributionMessage",
    "process_sender_key_distribution_message",
];

/// Where the group rules live once they are built.
const GROUPS: &str = "src/groups";

#[test]
fn no_group_protocol_is_used_before_it_is_measured() {
    for (folder, manifest) in crates() {
        for dependency in dependencies(&manifest) {
            assert!(
                !DEFERRED_CRATES
                    .iter()
                    .any(|name| dependency.starts_with(name)),
                "ADR-0056: src/{folder} must not depend on {dependency} before groups grow past 20"
            );
        }
    }
    for (path, source) in files("src", ".rs") {
        let used = SENDER_KEYS.iter().find(|name| source.contains(*name));
        assert!(
            used.is_none(),
            "ADR-0056: {path} must send one copy to each member instead of {used:?}"
        );
    }
}

#[test]
fn groups_carry_their_rules_as_tests() {
    if !root().join(GROUPS).exists() {
        return;
    }
    let required = [
        "a_group_has_at_most_twenty_members",
        "each_member_gets_a_separate_copy",
        "each_member_gets_a_separate_id_and_key_for_a_file",
        "unused_ids_hide_how_many_members_there_are",
        "different_messages_to_different_people_are_noticed",
        "every_client_checks_every_change_to_the_members",
        "removal_wins_after_a_split",
        "nobody_joins_without_agreeing",
        "removing_an_owner_needs_two_other_owners",
    ];
    let missing = missing_tests(&files(GROUPS, ".rs"), &required);
    assert!(missing.is_empty(), "ADR-0056: {missing:?} are missing");
}
