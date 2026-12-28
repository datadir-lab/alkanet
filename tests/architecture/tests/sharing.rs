// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0048.

use architecture_tests::boundary::missing_tests;
use architecture_tests::source::files;

#[test]
fn attacks_on_sharing_are_tested() {
    let sources = [
        files("src/envelope/core/tests", ".rs"),
        files("src/apps/desktop/tests", ".rs"),
    ];
    let required = [
        "a_position_is_not_more_exact_than_a_metre",
        "a_card_hides_nothing",
        "a_place_is_shared",
        "a_place_never_ends_up_in_another_chat",
        "a_contact_is_shared_only_by_asking_both",
    ];
    let missing = missing_tests(&sources.concat(), &required);
    assert!(missing.is_empty(), "ADR-0048: {missing:?} are missing");
}
