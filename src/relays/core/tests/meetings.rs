// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What a relay does with calls (ADR-0062).

use alkanet_relays_core::{
    CALL_FRAME, CallLimits, Joined, Leg, MEET_WAIT, Meetings, Refusal, Token,
};

const TOKEN: Token = Token([7; 32]);

/// Two sides that met at `now`, and their meeting.
fn met(now: u64) -> (Meetings, u64) {
    let mut meetings = Meetings::default();
    let Joined::Waiting { meeting } = meetings.join(TOKEN, now) else {
        panic!("the first side waits");
    };
    assert_eq!(meetings.join(TOKEN, now + 10), Joined::Met { meeting });
    (meetings, meeting)
}

#[test]
fn a_token_works_once() {
    let (mut meetings, meeting) = met(0);
    assert_eq!(meetings.join(TOKEN, 20), Joined::Refused(Refusal::NoAccess));
    meetings.hang_up(meeting);
    assert_eq!(meetings.join(TOKEN, 30), Joined::Refused(Refusal::NoAccess));
}

#[test]
fn a_token_expires_after_five_minutes_without_an_answer() {
    let mut meetings = Meetings::default();
    let Joined::Waiting { meeting } = meetings.join(TOKEN, 0) else {
        panic!("the first side waits");
    };
    assert!(meetings.is_waiting(meeting, MEET_WAIT - 1));
    assert!(!meetings.is_waiting(meeting, MEET_WAIT));
    let late = meetings.join(TOKEN, MEET_WAIT);
    assert_eq!(late, Joined::Refused(Refusal::NoAccess));
}

#[test]
fn the_relay_forwards_only_frames_of_one_size() {
    let (mut meetings, meeting) = met(0);
    assert_eq!(meetings.frame(meeting, Leg::First, CALL_FRAME, 20), Ok(()));
    for size in [0, CALL_FRAME - 1, CALL_FRAME + 1] {
        let refused = meetings.frame(meeting, Leg::Second, size, 20);
        assert_eq!(refused, Err(Refusal::Malformed));
    }
}

#[test]
fn only_the_two_sides_of_a_running_call_can_send() {
    let mut meetings = Meetings::default();
    let Joined::Waiting { meeting } = meetings.join(TOKEN, 0) else {
        panic!("the first side waits");
    };
    let early = meetings.frame(meeting, Leg::First, CALL_FRAME, 5);
    assert_eq!(early, Err(Refusal::NoAccess));
    let other = meetings.frame(meeting + 1, Leg::First, CALL_FRAME, 5);
    assert_eq!(other, Err(Refusal::NoAccess));
}

#[test]
fn a_call_cannot_go_faster_than_the_pace() {
    let (mut meetings, meeting) = met(0);
    let limit = CallLimits::default().frames_per_second * 5;
    for _ in 0..limit {
        assert_eq!(meetings.frame(meeting, Leg::First, CALL_FRAME, 100), Ok(()));
    }
    let fast = meetings.frame(meeting, Leg::First, CALL_FRAME, 100);
    assert_eq!(fast, Err(Refusal::Full));
    assert_eq!(
        meetings.frame(meeting, Leg::Second, CALL_FRAME, 100),
        Ok(())
    );
    assert_eq!(
        meetings.frame(meeting, Leg::First, CALL_FRAME, 5_100),
        Ok(())
    );
}

#[test]
fn a_call_ends_after_the_longest_time() {
    let (mut meetings, meeting) = met(0);
    let end = 10 + CallLimits::default().longest;
    assert_eq!(
        meetings.frame(meeting, Leg::First, CALL_FRAME, end - 1),
        Ok(())
    );
    let late = meetings.frame(meeting, Leg::First, CALL_FRAME, end);
    assert_eq!(late, Err(Refusal::Expired));
}

#[test]
fn the_relay_holds_a_limited_number_of_calls() {
    let limits = CallLimits {
        calls: 2,
        ..CallLimits::default()
    };
    let mut meetings = Meetings::new(limits);
    assert!(matches!(
        meetings.join(Token([1; 32]), 0),
        Joined::Waiting { .. }
    ));
    assert!(matches!(
        meetings.join(Token([2; 32]), 0),
        Joined::Waiting { .. }
    ));
    let full = meetings.join(Token([3; 32]), 0);
    assert_eq!(full, Joined::Refused(Refusal::Full));
    assert!(matches!(
        meetings.join(Token([1; 32]), 1),
        Joined::Met { .. }
    ));
}

#[test]
fn tokens_are_never_printed() {
    assert_eq!(format!("{TOKEN:?}"), "Token(..)");
}

#[test]
fn frames_that_tor_held_back_for_a_second_still_pass() {
    let (mut meetings, meeting) = met(0);
    let mut now = 0;
    for second in 0..10 {
        // Every third second, Tor holds a second of frames back and delivers them with the next.
        let frames = [50, 0, 100][second % 3];
        for _ in 0..frames {
            assert_eq!(meetings.frame(meeting, Leg::First, CALL_FRAME, now), Ok(()));
        }
        now += 1_000;
    }
}
