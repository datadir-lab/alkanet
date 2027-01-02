// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0073.

use architecture_tests::boundary::missing_tests;
use architecture_tests::source::files;

/// A move is told with a hello and an invite without keys, which older versions understand.
#[test]
fn a_move_uses_only_what_older_versions_understand() {
    let sources = files("src/messaging/core/src", ".rs");
    let (_, moving) = sources
        .iter()
        .find(|(path, _)| path.ends_with("moving.rs"))
        .expect("ADR-0073: the core has a slice for moving");
    assert!(
        moving.contains("Body::Hello {") && moving.contains("Between::Invite {"),
        "ADR-0073: a move is told with a hello and an invite"
    );
    assert!(
        !moving.contains("RelayRequest") && !moving.contains("Body::Unknown"),
        "ADR-0073: a move needs no new request and no new kind of event"
    );
    let (_, work) = sources
        .iter()
        .find(|(path, _)| path.ends_with("work.rs"))
        .expect("the core plans its work");
    assert!(
        work.contains("let relay = &mailbox.relay;"),
        "ADR-0073: every mailbox is looked into at its own relay"
    );
}

#[test]
fn a_move_is_covered_by_tests() {
    let sources = files("src/messaging/core/tests", ".rs");
    let required = [
        "a_move_refuses_a_relay_without_key_or_route_and_the_same_relay",
        "a_contact_learns_the_new_relay_and_no_message_is_lost",
        "an_older_move_never_wins_over_a_newer_one",
        "a_restart_during_a_move_keeps_every_mailbox",
        "a_move_during_a_move_keeps_both_old_mailboxes_until_they_are_empty",
        "whoever_uses_an_invite_after_a_move_learns_the_new_relay",
        "every_device_of_a_contact_and_our_own_follow_a_move",
        "an_old_direct_relay_is_not_looked_into_in_private_mode",
    ];
    let missing = missing_tests(&sources, &required);
    assert!(missing.is_empty(), "ADR-0073: {missing:?} are missing");
}
