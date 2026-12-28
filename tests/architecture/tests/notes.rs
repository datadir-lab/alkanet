// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0043.

use architecture_tests::boundary::missing_tests;
use architecture_tests::source::files;

#[test]
fn attacks_with_notes_are_tested() {
    let sources = [
        files("src/messaging/core/tests", ".rs"),
        files("src/apps/desktop/tests/chat", ".rs"),
    ];
    let required = [
        "nobody_can_touch_the_words_of_another",
        "a_reaction_is_a_sign_and_not_a_text",
        "a_picture_cannot_be_changed_into_a_text",
        "nothing_of_a_message_that_was_taken_back_is_left",
        "every_note_is_saved_at_once",
        "what_was_meant_for_one_chat_stays_out_of_others",
    ];
    let missing = missing_tests(&sources.concat(), &required);
    assert!(missing.is_empty(), "ADR-0043: {missing:?} are missing");
}
