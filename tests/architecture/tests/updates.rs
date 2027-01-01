// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0066.

use architecture_tests::boundary::missing_tests;
use architecture_tests::source::files;

#[test]
fn updates_are_tested_from_the_attackers_side() {
    let sources = [
        files("src/messaging/core/tests", ".rs"),
        files("src/envelope/core/tests", ".rs"),
    ];
    let required = [
        "nobody_gets_an_update_before_someone_is_chosen",
        "an_update_reaches_the_chosen_and_nobody_else",
        "no_copy_says_who_else_got_it",
        "copies_leave_at_their_own_random_times",
        "the_author_sees_how_many_got_it_and_never_who_looked",
        "taking_an_update_back_erases_it_everywhere",
        "it_ends_a_day_after_it_arrived_even_if_the_author_says_later",
        "it_ends_a_day_after_it_was_written_even_if_it_arrived_later",
        "one_that_arrives_too_late_is_never_shown_and_cannot_come_again",
        "erasing_leaves_nothing_on_the_disk_or_in_memory",
        "a_device_that_was_off_erases_when_it_starts",
        "the_authors_copies_end_after_a_day_and_are_not_sent_later",
        "an_update_cannot_be_forwarded_answered_reacted_to_or_changed",
        "a_forged_change_or_reaction_to_an_update_changes_nothing",
        "whoever_was_not_accepted_cannot_get_or_send_updates",
        "more_than_the_most_chosen_is_refused",
        "hiding_a_contact_shows_none_of_theirs_and_tells_them_nothing",
        "every_device_of_a_chosen_contact_shows_the_update",
        "looking_at_an_update_sends_nothing",
        "nothing_else_can_be_an_update",
        "an_older_version_sees_an_update_as_unknown_with_nothing_to_show",
    ];
    let missing = missing_tests(&sources.concat(), &required);
    assert!(missing.is_empty(), "ADR-0066: {missing:?} are missing");
}
