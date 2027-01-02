// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Sound in blocks of 20 ms for calls. Each block starts with what the decoder needs to know, as in the IMA
//! ADPCM blocks of WAV files, so a lost block does not spoil the next one.

use crate::{Line, RATE, STEP_COUNT};

/// Samples in one block: 20 ms.
pub const BLOCK_SAMPLES: usize = RATE / 50;
/// Bytes in one block: the last sample, the step and a zero, then two samples in each byte.
pub const BLOCK: usize = 4 + BLOCK_SAMPLES / 2;

/// Turns sound into blocks. It keeps the line from block to block, so the sound stays smooth.
#[derive(Default)]
pub struct BlockEncoder {
    line: Line,
}

impl BlockEncoder {
    /// One block. Missing samples are silent, more than [`BLOCK_SAMPLES`] are left out. Silence takes as many
    /// bytes as speech.
    #[must_use]
    pub fn encode(&mut self, samples: &[i16]) -> [u8; BLOCK] {
        let mut block = [0; BLOCK];
        let expected = i16::try_from(self.line.expected).unwrap_or(0);
        block[..2].copy_from_slice(&expected.to_le_bytes());
        block[2] = u8::try_from(self.line.step).unwrap_or(0);
        let mut sound = samples.iter().copied().chain(core::iter::repeat(0));
        for byte in &mut block[4..] {
            let low = self.line.code(sound.next().unwrap_or(0));
            let high = self.line.code(sound.next().unwrap_or(0));
            *byte = low | (high << 4);
        }
        block
    }
}

/// Turns blocks into sound. Every content is a valid block.
#[derive(Default)]
pub struct BlockDecoder;

impl BlockDecoder {
    /// The [`BLOCK_SAMPLES`] samples of one block.
    #[must_use]
    pub fn decode(&self, block: &[u8; BLOCK]) -> [i16; BLOCK_SAMPLES] {
        let mut line = Line {
            expected: i32::from(i16::from_le_bytes([block[0], block[1]])),
            step: usize::from(block[2]).min(STEP_COUNT - 1),
        };
        let mut samples = [0; BLOCK_SAMPLES];
        let codes = block[4..].iter().flat_map(|byte| [byte & 15, byte >> 4]);
        for (sample, code) in samples.iter_mut().zip(codes) {
            *sample = line.follow(code);
        }
        samples
    }
}

#[cfg(test)]
mod tests {
    use super::{BLOCK, BLOCK_SAMPLES, BlockDecoder, BlockEncoder};

    #[test]
    fn a_block_of_silence_is_as_long_as_a_block_of_speech() {
        let mut encoder = BlockEncoder::default();
        let speech: [i16; BLOCK_SAMPLES] =
            core::array::from_fn(|at| i16::try_from((at % 40) * 500).expect("it is not too loud"));
        assert_eq!(encoder.encode(&speech).len(), encoder.encode(&[]).len());
        assert_eq!(BLOCK, 164);
    }

    #[test]
    fn a_block_comes_back_close_to_what_was_said() {
        let mut encoder = BlockEncoder::default();
        let speech: [i16; BLOCK_SAMPLES] = core::array::from_fn(|at| {
            let place = i16::try_from(at % 40).expect("it is short");
            (20 - (place - 20).abs()) * 100
        });
        let decoder = BlockDecoder;
        for _ in 0..3 {
            let sound = decoder.decode(&encoder.encode(&speech));
            let far = sound.iter().zip(speech).skip(20);
            let worst = far.map(|(a, b)| (i32::from(*a) - i32::from(b)).abs()).max();
            assert!(worst.unwrap_or(0) < 1500, "{worst:?}");
        }
    }

    #[test]
    fn every_block_can_be_played() {
        let decoder = BlockDecoder;
        for fill in [0, 0x5a, 0xff] {
            let sound = decoder.decode(&[fill; BLOCK]);
            assert_eq!(sound.len(), BLOCK_SAMPLES);
        }
    }
}
