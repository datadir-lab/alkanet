// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Sound in frames of 20 ms. Every frame has the same size and leaves at the same pace, also in silence, so
//! sizes and times say nothing about the words (RFC 6562). A frame is its counter and then the sealed block.

use alkanet_crypto_core::{FRAME_TAG, FrameOpener, FrameSealer};
use alkanet_voice_core::{BLOCK, BLOCK_SAMPLES, BlockDecoder, BlockEncoder};

/// Milliseconds of sound in one frame.
pub const FRAME_MS: u64 = 20;
/// Bytes of sound in one frame before sealing.
pub const FRAME: usize = BLOCK;
/// Bytes of one frame on the way: the counter, the sealed sound and the tag.
pub const WIRE_FRAME: usize = 8 + FRAME + FRAME_TAG;

/// Says how many frames are due. It counts from the start, so a late tick does not slow the pace down.
pub struct Pacer {
    start: u64,
    sent: u64,
}

impl Pacer {
    /// `now` is in milliseconds.
    #[must_use]
    pub fn new(now: u64) -> Self {
        Self {
            start: now,
            sent: 0,
        }
    }

    /// How many frames to send now. Each is counted as sent.
    pub fn due(&mut self, now: u64) -> u64 {
        let total = now.saturating_sub(self.start) / FRAME_MS + 1;
        let due = total.saturating_sub(self.sent);
        self.sent += due;
        due
    }
}

/// Turns sound into frames for one direction of a call.
pub struct FrameSender<S> {
    sealer: S,
    encoder: BlockEncoder,
    counter: u64,
}

impl<S: FrameSealer> FrameSender<S> {
    #[must_use]
    pub fn new(sealer: S) -> Self {
        Self {
            sealer,
            encoder: BlockEncoder::default(),
            counter: 0,
        }
    }

    /// The next frame, from up to 20 ms of sound. Missing sound is silence, which looks the same as speech.
    /// `None` if sealing failed: the call ends then.
    pub fn next(&mut self, samples: &[i16]) -> Option<[u8; WIRE_FRAME]> {
        let block = self.encoder.encode(samples);
        let sealed = self.sealer.seal(self.counter, &block).ok()?;
        let mut frame = [0; WIRE_FRAME];
        frame[..8].copy_from_slice(&self.counter.to_be_bytes());
        let body = frame.get_mut(8..)?;
        (body.len() == sealed.len()).then(|| body.copy_from_slice(&sealed))?;
        self.counter = self.counter.checked_add(1)?;
        Some(frame)
    }
}

/// Why a frame was not played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// It is not one frame long.
    Size,
    /// Its counter is not newer than the last frame played: old, repeated, or too late.
    Old,
    /// It was changed, or belongs to another call or direction.
    Changed,
}

/// Turns frames from the other side into sound. Each counter is played once, and only newer than the last.
pub struct FrameReceiver<O> {
    opener: O,
    decoder: BlockDecoder,
    last: Option<u64>,
}

impl<O: FrameOpener> FrameReceiver<O> {
    #[must_use]
    pub fn new(opener: O) -> Self {
        Self {
            opener,
            decoder: BlockDecoder,
            last: None,
        }
    }

    /// The 20 ms of sound in one frame.
    ///
    /// # Errors
    /// If the frame is refused. A refused frame changes nothing.
    pub fn receive(&mut self, frame: &[u8]) -> Result<[i16; BLOCK_SAMPLES], Refused> {
        let frame: &[u8; WIRE_FRAME] = frame.try_into().map_err(|_| Refused::Size)?;
        let (counter, sealed) = frame.split_at(8);
        let counter = u64::from_be_bytes(counter.try_into().map_err(|_| Refused::Size)?);
        if self.last.is_some_and(|last| counter <= last) {
            return Err(Refused::Old);
        }
        let block = self.opener.open(counter, sealed);
        let block = block.map_err(|_| Refused::Changed)?;
        let block: &[u8; BLOCK] = block.as_slice().try_into().map_err(|_| Refused::Changed)?;
        self.last = Some(counter);
        Ok(self.decoder.decode(block))
    }
}
