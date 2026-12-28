// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0046.

use architecture_tests::boundary::missing_tests;
use architecture_tests::source::files;

#[test]
fn attacks_on_opening_once_are_tested() {
    let sources = [
        files("src/messaging/core/tests", ".rs"),
        files("src/envelope/core/tests", ".rs"),
        files("src/apps/desktop/tests", ".rs"),
    ];
    let required = [
        "it_opens_once_and_never_again",
        "its_author_keeps_no_copy",
        "nobody_is_told_that_it_was_opened",
        "it_does_not_come_back",
        "nobody_can_limit_what_we_sent",
        "only_pieces_open_once",
        "a_picture_is_seen_once_and_then_gone",
    ];
    let missing = missing_tests(&sources.concat(), &required);
    assert!(missing.is_empty(), "ADR-0046: {missing:?} are missing");
}
