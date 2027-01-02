// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The reference model passes every scenario, for every seed, on a perfect and on a poor network.

use group_tests::exam::exam;
use group_tests::model::Reference;
use group_tests::scenarios::{s1, s2, s3, s4, s5, s6, s7, s8, s9, s10, s11, s12, s13, s14, s15};

#[test]
fn an_added_member_reads_only_what_was_sent_after_the_add() {
    exam(s1::<Reference>);
}

#[test]
fn a_removed_member_reads_nothing_sent_after_the_removal() {
    exam(s2::<Reference>);
}

#[test]
fn every_client_checks_every_change_to_the_members() {
    exam(s3::<Reference>);
}

#[test]
fn removing_an_owner_needs_two_other_owners() {
    exam(s4::<Reference>);
}

#[test]
fn removal_wins_after_a_split() {
    exam(s5::<Reference>);
}

#[test]
fn two_who_remove_each_other_are_both_removed() {
    exam(s6::<Reference>);
}

#[test]
fn a_removal_beats_a_promotion_at_the_same_time() {
    exam(s7::<Reference>);
}

#[test]
fn only_a_re_add_after_the_removal_brings_someone_back() {
    exam(s8::<Reference>);
}

#[test]
fn a_member_away_for_days_reads_what_was_sent_meanwhile() {
    exam(s9::<Reference>);
}

#[test]
fn a_member_removed_while_away_is_not_heard_and_learns_it() {
    exam(s10::<Reference>);
}

#[test]
fn a_backdated_change_by_a_removed_admin_is_void() {
    exam(s11::<Reference>);
}

#[test]
fn a_group_without_owners_still_talks_and_gets_no_new_owner() {
    exam(s12::<Reference>);
}

#[test]
fn forged_changed_and_replayed_changes_are_refused() {
    exam(s13::<Reference>);
}

#[test]
fn random_changes_across_splits_end_in_the_state_of_the_model() {
    exam(s14::<Reference>);
}

#[test]
fn one_owner_alone_cannot_make_puppet_owners() {
    exam(s15::<Reference>);
}
