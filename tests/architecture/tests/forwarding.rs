// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0047.

use architecture_tests::boundary::missing_tests;
use architecture_tests::source::files;

#[test]
fn attacks_on_forwarding_are_tested() {
    let sources = [
        files("src/messaging/core/tests", ".rs"),
        files("src/envelope/core/tests", ".rs"),
        files("src/apps/desktop/tests", ".rs"),
    ];
    let required = [
        "nobody_learns_from_whom_it_is",
        "an_answer_is_forwarded_without_what_it_answers",
        "what_should_not_stay_is_not_forwarded",
        "either_everyone_gets_it_or_nobody",
        "forwarded_words_cannot_be_changed",
        "nothing_else_is_forwarded",
        "forwarding_stays_inside_one_account",
    ];
    let missing = missing_tests(&sources.concat(), &required);
    assert!(missing.is_empty(), "ADR-0047: {missing:?} are missing");
}
