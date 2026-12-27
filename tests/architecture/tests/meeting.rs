// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0036 and ADR-0037.

use architecture_tests::boundary::missing_tests;
use architecture_tests::source::files;

#[test]
fn attacks_with_names_are_tested() {
    let required = [
        "a_new_own_name_is_told_only_to_whom_we_choose",
        "a_stranger_cannot_be_told_our_name",
        "we_can_see_who_knows_which_name",
        "a_name_that_was_taken_back_does_not_return_with_a_late_message",
        "a_contact_who_takes_the_name_of_another_is_pointed_out",
    ];
    let missing = missing_tests(&files("src/messaging/core", ".rs"), &required);
    assert!(
        missing.is_empty(),
        "ADR-0036: src/messaging/core lacks {missing:?}"
    );
}

#[test]
fn attacks_with_introductions_are_tested() {
    let required = [
        "two_people_meet_if_both_agree",
        "a_dishonest_friend_is_found_by_comparing",
        "nobody_can_send_someone_else_to_an_introduction",
        "an_agreement_counts_once_and_only_from_who_was_asked",
        "suggestions_cannot_fill_the_screen_or_come_from_strangers",
    ];
    let missing = missing_tests(&files("src/messaging/core", ".rs"), &required);
    assert!(
        missing.is_empty(),
        "ADR-0037: src/messaging/core lacks {missing:?}"
    );
}
