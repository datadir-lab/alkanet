// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0049 and ADR-0065, also with ADR-0070.

use architecture_tests::boundary::missing_tests;
use architecture_tests::source::{files, read};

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
        // The keychain opens the chats only when the app starts.
        "a_locked_app_never_reads_the_keychain",
    ];
    let missing = missing_tests(&sources.concat(), &required);
    assert!(missing.is_empty(), "ADR-0049: {missing:?} are missing");
}

#[test]
fn the_window_is_kept_out_of_screenshots() {
    let sources = files("src", ".rs");
    let required = [
        "the_window_is_hidden_from_screenshots_before_it_is_shown",
        "the_choice_of_the_person_reaches_the_window",
        "a_locked_app_hides_the_window_again",
        "screenshots_can_be_allowed",
        "no_switch_where_the_system_cannot_hide_the_window",
        "older_choices_keep_the_window_out_of_screenshots",
    ];
    let missing = missing_tests(&sources, &required);
    assert!(missing.is_empty(), "ADR-0065: {missing:?} are missing");
    let lib = read("src/apps/desktop/src/lib.rs");
    assert!(
        lib.contains(".exclude_from_capture(true)"),
        "ADR-0065: the window must ask to be left out of screenshots before its first picture"
    );
}
