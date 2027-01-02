// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The sound of voice messages: IMA ADPCM with 16,000 samples a second, one channel and 4 bits for each sample.
//! Unlike formats with a changing bitrate, the size says nothing about the words.

#![no_std]

extern crate alloc;

mod block;
#[cfg(test)]
mod tests;

pub use block::{BLOCK, BLOCK_SAMPLES, BlockDecoder, BlockEncoder};

use alloc::vec::Vec;

/// Samples in a second.
pub const RATE: usize = 16_000;
/// Two samples fit into a byte.
const SECOND: usize = RATE / 2;
/// The longest recording. It fills a chat's largest attachment.
pub const MAX_SECONDS: usize = 120;

const STEPS: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66,
    73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449,
    494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272,
    2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493,
    10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];

/// What both sides know after each sample.
#[derive(Default)]
struct Line {
    expected: i32,
    step: usize,
}

/// The step table has this many places.
const STEP_COUNT: usize = STEPS.len();

impl Line {
    /// The next sample. Every code from 0 to 15 is allowed.
    fn follow(&mut self, code: u8) -> i16 {
        let step = STEPS[self.step];
        let parts = [(4, step), (2, step >> 1), (1, step >> 2)];
        let used = parts.iter().filter(|(bit, _)| code & bit != 0);
        let change = (step >> 3) + used.map(|(_, part)| part).sum::<i32>();
        let change = if code & 8 == 0 { change } else { -change };
        let sample = i16::try_from(self.expected + change);
        let edge = if change < 0 { i16::MIN } else { i16::MAX };
        let sample = sample.unwrap_or(edge);
        self.expected = i32::from(sample);
        self.step = match code & 7 {
            0..=3 => self.step.saturating_sub(1),
            large => (self.step + usize::from(large - 3) * 2).min(STEPS.len() - 1),
        };
        sample
    }

    /// The code that comes closest to this sample.
    fn code(&mut self, sample: i16) -> u8 {
        let change = i32::from(sample) - self.expected;
        let mut code = if change < 0 { 8 } else { 0 };
        let mut rest = change.abs();
        let step = STEPS[self.step];
        for (bit, part) in [(4, step), (2, step >> 1), (1, step >> 2)] {
            if rest >= part {
                code |= bit;
                rest -= part;
            }
        }
        self.follow(code);
        code
    }
}

/// Whole seconds of sound. The rest of the last second is silent. `None` if there is no sound, or more than
/// [`MAX_SECONDS`].
#[must_use]
pub fn encode(samples: &[i16]) -> Option<Vec<u8>> {
    let seconds = samples.len().div_ceil(RATE);
    if !(1..=MAX_SECONDS).contains(&seconds) {
        return None;
    }
    let mut line = Line::default();
    let mut sound = samples.iter().copied().chain(core::iter::repeat(0));
    let mut next = || line.code(sound.next().unwrap_or(0));
    let bytes = (0..seconds * SECOND).map(|_| next() | (next() << 4));
    Some(bytes.collect())
}

/// How long a recording is. `None` if these bytes cannot be one.
#[must_use]
pub fn seconds(recording: &[u8]) -> Option<usize> {
    let seconds = recording.len() / SECOND;
    let is_whole = recording.len().is_multiple_of(SECOND);
    (is_whole && (1..=MAX_SECONDS).contains(&seconds)).then_some(seconds)
}

/// The sound of a recording. `None` if these bytes cannot be one.
#[must_use]
pub fn decode(recording: &[u8]) -> Option<Vec<i16>> {
    seconds(recording)?;
    let mut line = Line::default();
    let codes = recording.iter().flat_map(|byte| [byte & 15, byte >> 4]);
    Some(codes.map(|code| line.follow(code)).collect())
}

/// How loud each of `count` equal parts is, from 0 to 100, compared with the loudest.
#[must_use]
pub fn levels(samples: &[i16], count: usize) -> Vec<u8> {
    let size = samples.len().div_ceil(count.max(1)).max(1);
    let loudest = |part: &[i16]| {
        let sizes = part.iter().map(|sample| sample.unsigned_abs());
        u32::from(sizes.max().unwrap_or(0))
    };
    let parts: Vec<u32> = samples.chunks(size).map(loudest).collect();
    let most = parts.iter().copied().max().unwrap_or(0).max(1);
    let level = |part: u32| u8::try_from(part * 100 / most).unwrap_or(100);
    parts.into_iter().map(level).collect()
}
