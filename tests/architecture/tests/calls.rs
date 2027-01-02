// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0069.

use architecture_tests::boundary::missing_tests;
use architecture_tests::source::files;

/// The rules of calls, and the attacks on their frames.
const REQUIRED: [&str; 21] = [
    "a_stranger_cannot_ring",
    "calls_are_off_until_allowed",
    "ringing_tells_the_caller_nothing",
    "silence_and_speech_look_the_same",
    "an_old_or_changed_frame_is_refused",
    "a_changed_frame_or_counter_is_refused",
    "each_direction_has_its_own_key",
    "a_call_stops_ringing_after_five_minutes",
    "a_token_works_once",
    "a_token_expires_after_five_minutes_without_an_answer",
    "the_relay_forwards_only_frames_of_one_size",
    "a_call_cannot_go_faster_than_the_pace",
    "a_call_survives_tor_holding_frames_back_for_three_seconds",
    "the_relay_holds_a_limited_number_of_calls",
    "someone_who_is_not_a_contact_cannot_ring",
    "calls_with_a_contact_are_off_until_allowed",
    "ringing_and_declining_send_nothing_back",
    "an_old_offer_does_not_ring",
    "a_call_never_leaves_tor",
    "a_call_waits_instead_of_using_a_weaker_route",
    "two_sides_meet_at_the_relay_and_frames_cross_both_ways",
];

#[test]
fn calls_carry_their_rules_as_tests() {
    let sources = [
        files("src/calls", ".rs"),
        files("src/crypto/adapters/calls", ".rs"),
        files("src/relays/core", ".rs"),
        files("src/messaging/core/tests/meeting", ".rs"),
        files("src/routes/core", ".rs"),
        files("tests/e2e/tests", ".rs"),
    ];
    let missing = missing_tests(&sources.concat(), &REQUIRED);
    assert!(missing.is_empty(), "ADR-0069: {missing:?} are missing");
}

#[test]
fn calls_use_no_other_route() {
    for (path, source) in files("src/calls", ".rs") {
        let reaches_out = ["std::net", "TcpStream", "UdpSocket", "routes_direct"]
            .iter()
            .find(|name| source.contains(*name));
        assert!(
            reaches_out.is_none(),
            "ADR-0069: {path} must not reach the network ({reaches_out:?}); calls travel only through Tor"
        );
    }
}
