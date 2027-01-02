// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0072.

use architecture_tests::boundary::missing_tests;
use architecture_tests::source::files;

#[test]
fn copied_devices_are_noticed_by_numbered_events() {
    let sources = [
        files("src/messaging/core/tests", ".rs"),
        files("src/messaging/core/src", ".rs"),
        files("src/envelope/core/tests", ".rs"),
    ];
    let required = [
        "a_copy_with_the_same_message_key_is_noticed",
        "a_copy_that_moved_on_is_noticed_by_its_numbers",
        "an_older_version_after_numbered_events_is_noticed",
        "a_copy_of_an_own_device_is_noticed_by_the_other_devices",
        "putting_back_an_older_state_is_noticed",
        "a_crash_without_old_files_reuses_no_number",
        "the_same_bytes_again_from_a_relay_say_nothing",
        "gaps_and_late_messages_say_nothing",
        "unblocking_lasts_until_the_next_fork",
        "a_copy_that_only_reads_is_not_noticed",
        "events_with_a_chain_keep_their_bytes",
        "the_largest_events_still_fit_with_a_chain",
    ];
    let missing = missing_tests(&sources.concat(), &required);
    assert!(missing.is_empty(), "ADR-0072: {missing:?} are missing");
}

/// Every event that names lists takes its number in one place, so that no kind of event escapes the chain.
#[test]
fn every_event_with_lists_is_numbered() {
    for (path, source) in files("src/messaging/core/src", ".rs") {
        let builds = source.contains("Event {") && source.contains("lists");
        let encodes = source.contains(".encode()?") || source.contains("encode().ok()");
        let allowed = ["chained.rs", "copies.rs", "event.rs"];
        if builds && encodes && !allowed.iter().any(|file| path.ends_with(file)) {
            assert!(
                source.contains("self.numbered("),
                "ADR-0072: {path} encodes an event without `Client::numbered`"
            );
        }
    }
}

/// The hash is SHA-256 in the adapter, and Signal's library is not changed for it.
#[test]
fn the_chain_hash_is_sha_256_beside_the_sessions() {
    let hash = files("src/crypto/adapters/signal/src", ".rs")
        .into_iter()
        .find(|(path, _)| path.ends_with("hash.rs"))
        .expect("the adapter hashes");
    assert!(
        hash.1.contains("impl Hasher for SignalSessions") && hash.1.contains("Sha256::new()"),
        "ADR-0072: the adapter must hash chains with SHA-256"
    );
}
