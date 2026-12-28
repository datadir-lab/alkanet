// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0049.

use architecture_tests::boundary::missing_tests;
use architecture_tests::source::files;

#[test]
fn attacks_on_a_locked_app_are_tested() {
    let sources = [
        files("tests/e2e/tests", ".rs"),
        files("src/apps/desktop/tests", ".rs"),
    ];
    let required = [
        "keys_leave_the_memory_while_a_request_is_on_its_way",
        "a_locked_app_shows_and_keeps_nothing",
        "it_locks_after_a_pause",
        "the_first_press_after_a_pause_locks",
        "whoever_types_is_not_interrupted",
        "the_list_can_leave_out_what_was_written",
    ];
    let missing = missing_tests(&sources.concat(), &required);
    assert!(missing.is_empty(), "ADR-0049: {missing:?} are missing");
}
