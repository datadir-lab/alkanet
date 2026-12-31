// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0036, ADR-0037, ADR-0038, ADR-0040, ADR-0054 and ADR-0062.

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

#[test]
fn attacks_on_public_addresses_are_tested() {
    let required = [
        "a_relay_cannot_take_over_a_public_address",
        "a_relay_cannot_exchange_the_card_at_an_address",
        "a_public_address_cannot_be_flooded",
        "a_stranger_gets_nothing_from_a_public_address_before_we_agree",
        "nobody_gets_into_a_chat_through_the_public_address",
        "a_replaced_address_leads_nowhere_and_contacts_stay",
        "an_account_with_private_chats_gets_no_public_address",
        "keys_at_a_public_address_change_every_week",
        "old_keys_are_deleted_after_two_weeks_at_the_latest",
        "a_first_message_with_reusable_keys_counts_once",
        "two_accounts_with_the_same_places_do_not_mix",
        "the_public_account_shares_nothing_with_private_chats",
        "withdrawn_reusable_keys_open_nothing_that_was_recorded",
    ];
    let missing = missing_tests(&files("src", ".rs"), &required);
    assert!(missing.is_empty(), "ADR-0038: src lacks {missing:?}");
}

#[test]
fn pictures_are_part_of_the_chat() {
    let required = [
        "strangers_cannot_send_pictures",
        "a_picture_cannot_be_exchanged_piece_by_piece",
        "a_picture_cannot_take_the_place_of_a_message",
        "a_picture_fails_as_a_whole",
        "pictures_have_a_limit_and_nothing_is_sent_beyond_it",
    ];
    let missing = missing_tests(&files("src/messaging/core", ".rs"), &required);
    assert!(missing.is_empty(), "ADR-0040: messaging lacks {missing:?}");
}

#[test]
fn pictures_are_read_when_needed() {
    let required = [
        "a_restored_client_holds_no_bytes_of_its_pictures",
        "new_pieces_stay_in_memory_until_they_are_saved",
        "a_forgotten_chat_cannot_be_read",
        "opening_returns_the_places_of_pieces_but_not_their_bytes",
        "a_piece_of_a_forgotten_chat_cannot_be_read",
        "one_account_cannot_read_a_piece_of_the_other",
        "a_picture_is_forwarded_after_a_restart",
        "nothing_of_it_is_in_the_store_after_it_is_opened",
    ];
    let missing = missing_tests(&files("src", ".rs"), &required);
    assert!(missing.is_empty(), "ADR-0054: src lacks {missing:?}");
}

#[test]
fn attacks_with_pictures_of_people_are_tested() {
    let required = [
        "a_new_own_picture_is_given_only_to_whom_we_choose",
        "a_stranger_cannot_get_our_picture",
        "pictures_from_people_who_were_not_accepted_are_dropped",
        "we_can_see_who_has_which_picture",
        "a_picture_that_was_taken_back_does_not_return_with_a_late_message",
        "the_private_picture_is_never_given_to_the_public_account",
        "a_picture_from_a_contact_is_checked_before_it_is_shown",
        "nothing_hidden_in_a_profile_picture_is_sent",
    ];
    let missing = missing_tests(&files("src", ".rs"), &required);
    assert!(missing.is_empty(), "ADR-0062: src lacks {missing:?}");
}
