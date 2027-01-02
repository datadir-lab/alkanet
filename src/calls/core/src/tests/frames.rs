// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What the receiver plays. A checksum stands in for the real keys, which `src/crypto/adapters/calls` tests.

use crate::{FrameReceiver, FrameSender, Refused, WIRE_FRAME};
use alkanet_crypto_core::{CryptoError, FRAME_TAG, FrameOpener, FrameSealer};
use alloc::vec::Vec;

/// A tag that depends on the counter and every byte. No secret: only for the receiver's rules.
struct Checksum;

fn tag(counter: u64, frame: &[u8]) -> [u8; FRAME_TAG] {
    let mut tag = [0_u8; FRAME_TAG];
    let bytes = counter
        .to_be_bytes()
        .into_iter()
        .chain(frame.iter().copied());
    for (at, byte) in bytes.enumerate() {
        let place = &mut tag[at % FRAME_TAG];
        *place = place.rotate_left(3) ^ byte;
    }
    tag
}

impl FrameSealer for Checksum {
    fn seal(&self, counter: u64, frame: &[u8]) -> Result<Vec<u8>, CryptoError> {
        Ok([frame, &tag(counter, frame)].concat())
    }
}

impl FrameOpener for Checksum {
    fn open(&self, counter: u64, sealed: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let (frame, given) = sealed.split_at(sealed.len().saturating_sub(FRAME_TAG));
        let fits = given == tag(counter, frame);
        fits.then(|| frame.to_vec()).ok_or(CryptoError::Invalid)
    }
}

/// A wave that goes up and down in straight lines.
fn speech() -> Vec<i16> {
    (0..320)
        .map(|at| (20 - (at % 40 - 20_i16).abs()) * 100)
        .collect()
}

#[test]
fn an_old_or_changed_frame_is_refused() {
    let mut sender = FrameSender::new(Checksum);
    let mut receiver = FrameReceiver::new(Checksum);
    let mut next = || sender.next(&speech()).expect("it seals");
    let (first, second, mut changed, mut renumbered) = (next(), next(), next(), next());
    changed[WIRE_FRAME - 20] ^= 1;
    renumbered[7] ^= 1;
    assert!(receiver.receive(&first).is_ok());
    assert_eq!(receiver.receive(&first), Err(Refused::Old));
    assert!(receiver.receive(&second).is_ok());
    assert_eq!(receiver.receive(&first), Err(Refused::Old));
    assert_eq!(receiver.receive(&changed), Err(Refused::Changed));
    assert_eq!(receiver.receive(&renumbered), Err(Refused::Changed));
    assert_eq!(receiver.receive(&first[1..]), Err(Refused::Size));
}

#[test]
fn a_lost_frame_does_not_stop_the_sound() {
    let mut sender = FrameSender::new(Checksum);
    let mut receiver = FrameReceiver::new(Checksum);
    for at in 0..6 {
        let frame = sender.next(&speech()).expect("it seals");
        if at == 2 {
            continue;
        }
        let sound = receiver.receive(&frame).expect("it opens");
        let error = sound.iter().zip(speech()).skip(40);
        let worst = error
            .map(|(a, b)| (i32::from(*a) - i32::from(b)).abs())
            .max();
        assert!(worst.unwrap_or(0) < 1_500, "{worst:?}");
    }
}
