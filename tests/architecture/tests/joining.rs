// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0067.

use architecture_tests::boundary::missing_tests;
use architecture_tests::source::files;

#[test]
fn starting_from_an_invite_is_tested() {
    let sources = [
        files("src/apps/desktop/tests/chat", ".rs"),
        files("tests/e2e/tests", ".rs"),
    ];
    let required = [
        "a_newcomer_starts_from_an_invite_without_a_relay",
        "a_damaged_or_expired_invite_creates_no_account",
        "a_public_address_works_like_an_invite",
        "people_who_know_a_relay_still_type_it",
        "the_invite_form_fits_a_small_phone",
        "a_newcomer_starts_from_an_invite_and_talks_over_one_relay",
    ];
    let missing = missing_tests(&sources.concat(), &required);
    assert!(missing.is_empty(), "ADR-0067: {missing:?} are missing");
}
