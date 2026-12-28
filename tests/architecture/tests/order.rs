// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0044.

use architecture_tests::boundary::missing_tests;
use architecture_tests::source::files;

#[test]
fn attacks_with_order_are_tested() {
    let sources = [
        files("src/messaging/core/tests", ".rs"),
        files("src/apps/desktop/tests/chat", ".rs"),
    ];
    let required = [
        "nobody_is_told_how_we_keep_our_chats",
        "labels_and_stars_are_saved_at_once",
        "a_request_cannot_be_put_away",
        "a_star_does_not_keep_a_message",
        "a_word_leads_to_its_message",
    ];
    let missing = missing_tests(&sources.concat(), &required);
    assert!(missing.is_empty(), "ADR-0044: {missing:?} are missing");
}
