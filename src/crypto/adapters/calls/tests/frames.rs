// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Attacks on the frames of a call, with the real keys (ADR-0057).

use alkanet_crypto_calls::{Receiving, Sending, call_keys};
use alkanet_crypto_core::{FrameOpener, FrameSealer, Side};

const OFFER: [u8; 32] = [1; 32];
const ANSWER: [u8; 32] = [2; 32];

fn keys(side: Side) -> (Sending, Receiving) {
    call_keys(&OFFER, &ANSWER, side).expect("keys are made")
}

#[test]
fn a_changed_frame_or_counter_is_refused() {
    let (send, _) = keys(Side::Caller);
    let (_, receive) = keys(Side::Callee);
    let frame = send.seal(7, b"twenty milliseconds").expect("it seals");
    assert!(receive.open(7, &frame).is_ok());
    assert!(receive.open(8, &frame).is_err());
    for at in [0, frame.len() - 1] {
        let mut changed = frame.clone();
        changed[at] ^= 1;
        assert!(receive.open(7, &changed).is_err());
    }
    assert!(receive.open(7, &frame[1..]).is_err());
}

#[test]
fn each_direction_has_its_own_key() {
    let (we_send, we_receive) = keys(Side::Caller);
    let (they_send, they_receive) = keys(Side::Callee);
    let frame = we_send.seal(0, b"hello").expect("it seals");
    assert!(they_receive.open(0, &frame).is_ok());
    assert!(we_receive.open(0, &frame).is_err());
    let back = they_send.seal(0, b"hello").expect("it seals");
    assert_ne!(frame, back);
    assert!(we_receive.open(0, &back).is_ok());
}

#[test]
fn another_call_cannot_open_the_frames() {
    let (send, _) = keys(Side::Caller);
    let (_, other) = call_keys(&OFFER, &[3; 32], Side::Callee).expect("keys are made");
    let frame = send.seal(0, b"hello").expect("it seals");
    assert!(other.open(0, &frame).is_err());
}
