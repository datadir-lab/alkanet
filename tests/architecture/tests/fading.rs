// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0045.

use architecture_tests::boundary::missing_tests;
use architecture_tests::source::files;

#[test]
fn attacks_with_time_are_tested() {
    let sources = [
        files("src/messaging/core/tests", ".rs"),
        files("src/envelope/core/tests", ".rs"),
    ];
    let required = [
        "a_message_disappears_on_both_devices_and_disks",
        "nobody_can_make_the_messages_of_another_stay",
        "nobody_can_make_our_older_messages_disappear",
        "what_waits_too_long_is_never_sent",
        "a_waiting_change_goes_with_its_message",
        "nothing_else_fits_inside",
    ];
    let missing = missing_tests(&sources.concat(), &required);
    assert!(missing.is_empty(), "ADR-0045: {missing:?} are missing");
}
