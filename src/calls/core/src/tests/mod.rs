// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The rules of ADR-0062 that need no real keys. The keys are tested in `src/crypto/adapters/calls`.

mod frames;

use crate::{
    CallId, Caller, Calling, FRAME_MS, FrameSender, Pacer, RING_MS, Signal, WIRE_FRAME, admit,
};
use alkanet_crypto_core::{CryptoError, FRAME_TAG, FrameSealer, Side};
use alloc::vec::Vec;

/// Adds a tag of zeros. Only the sizes matter here.
struct Plain;

impl FrameSealer for Plain {
    fn seal(&self, _counter: u64, frame: &[u8]) -> Result<Vec<u8>, CryptoError> {
        Ok([frame, &[0; FRAME_TAG]].concat())
    }
}

const FRIEND: Caller = Caller::Contact {
    calls_allowed: true,
};

fn offer() -> (Calling, Signal) {
    Calling::start(CallId([1; 16]), [2; 32], [3; 32], 1_000)
}

#[test]
fn a_stranger_cannot_ring() {
    let (_, offer) = offer();
    assert!(admit(&offer, Caller::Stranger).is_none());
}

#[test]
fn calls_are_off_until_allowed() {
    let (_, offer) = offer();
    let not_yet = Caller::Contact {
        calls_allowed: false,
    };
    assert!(admit(&offer, not_yet).is_none());
    assert!(admit(&offer, FRIEND).is_some());
}

#[test]
fn only_an_offer_can_ring() {
    let id = CallId([1; 16]);
    for signal in [
        Signal::Answer {
            id,
            secret: [2; 32],
        },
        Signal::HangUp { id },
    ] {
        assert!(admit(&signal, FRIEND).is_none());
    }
}

#[test]
fn ringing_tells_the_caller_nothing() {
    let (_, offer) = offer();
    let ringing = admit(&offer, FRIEND).expect("a friend may ring");
    // Ringing and declining return nothing that could be sent. Only accepting makes an answer.
    let () = ringing.decline();
    let ringing = admit(&offer, FRIEND).expect("a friend may ring");
    let (running, answer) = ringing.accept([4; 32]);
    assert_eq!(running.side, Side::Callee);
    assert!(matches!(answer, Signal::Answer { .. }));
}

#[test]
fn both_sides_hold_the_same_secrets() {
    let (calling, offer) = offer();
    let (theirs, answer) = admit(&offer, FRIEND)
        .expect("a friend may ring")
        .accept([4; 32]);
    let Ok(ours) = calling.answered(&answer) else {
        panic!("the answer fits");
    };
    assert_eq!(ours.side, Side::Caller);
    assert_eq!(
        (ours.offer, ours.answer, ours.token),
        (theirs.offer, theirs.answer, theirs.token)
    );
}

#[test]
fn an_answer_to_another_call_does_not_count() {
    let (calling, _) = offer();
    let other = Signal::Answer {
        id: CallId([9; 16]),
        secret: [4; 32],
    };
    assert!(calling.answered(&other).is_err());
}

#[test]
fn a_call_stops_ringing_after_five_minutes() {
    let (calling, _) = offer();
    assert!(!calling.is_over(1_000 + RING_MS - 1));
    assert!(calling.is_over(1_000 + RING_MS));
}

#[test]
fn signals_come_back_unchanged_and_wrong_lengths_are_refused() {
    let (_, offer) = offer();
    let bytes = offer.encode();
    assert!(Signal::decode(&bytes) == Ok(offer));
    assert!(Signal::decode(&bytes[..bytes.len() - 1]).is_err());
    assert!(Signal::decode(&[7; 17]).is_err());
}

#[test]
fn silence_and_speech_look_the_same() {
    let speech: Vec<i16> = (0..320).map(|at| (at % 50) * 300).collect();
    let mut sent = [Vec::new(), Vec::new()];
    for (sound, times) in [&[][..], &speech[..]].into_iter().zip(&mut sent) {
        let mut pacer = Pacer::new(5_000);
        let mut sender = FrameSender::new(Plain);
        for now in (5_000..6_000).step_by(7) {
            for _ in 0..pacer.due(now) {
                let frame = sender.next(sound).expect("it seals");
                times.push((now, frame.len()));
            }
        }
    }
    assert_eq!(sent[0], sent[1]);
    assert!(sent[0].iter().all(|(_, size)| *size == WIRE_FRAME));
    assert_eq!(
        sent[0].len(),
        usize::try_from(1_000 / FRAME_MS).expect("small")
    );
}

#[test]
fn a_late_tick_catches_up_without_slowing_the_pace() {
    let mut pacer = Pacer::new(0);
    assert_eq!(pacer.due(0), 1);
    assert_eq!(pacer.due(10), 0);
    assert_eq!(pacer.due(100), 5);
    assert_eq!(pacer.due(119), 0);
    assert_eq!(pacer.due(120), 1);
}
