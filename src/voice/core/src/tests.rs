// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

use crate::{MAX_SECONDS, RATE, decode, encode, levels, seconds};
use alloc::vec;
use alloc::vec::Vec;

/// A wave that goes up and down in straight lines, `period` samples long.
fn wave(length: usize, period: usize, height: i32) -> Vec<i16> {
    let half = i32::try_from(period / 2).expect("it is short");
    let at = |at: usize| {
        let place = i32::try_from(at % period).expect("it is short");
        let up = if place < half {
            place
        } else {
            2 * half - place
        };
        i16::try_from(up * 2 * height / half - height).expect("it is not too loud")
    };
    (0..length).map(at).collect()
}

/// Pseudorandom, and always the same.
fn noise(length: usize) -> Vec<u8> {
    let mut state = 7_u32;
    let mut next = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        state.to_be_bytes()[0]
    };
    (0..length).map(|_| next()).collect()
}

fn energy(samples: impl Iterator<Item = i64>) -> i64 {
    samples.map(|sample| sample * sample).sum()
}

#[test]
fn speech_sounds_the_same_afterwards() {
    for (period, height) in [(160, 8_000), (40, 12_000), (400, 500)] {
        let before = wave(RATE, period, height);
        let after = decode(&encode(&before).unwrap()).unwrap();
        assert_eq!(after.len(), before.len());
        let pairs = before.iter().zip(&after);
        let wrong = energy(pairs.map(|(one, other)| i64::from(*one) - i64::from(*other)));
        let all = energy(before.iter().map(|sample| i64::from(*sample)));
        assert!(wrong * 100 < all, "less than 1% of {period} is noise");
    }
}

/// An attack: guess from the size what was said, or whether anything was.
#[test]
fn the_size_depends_only_on_the_length() {
    let loud: Vec<i16> = noise(RATE * 3)
        .iter()
        .map(|byte| i16::from(*byte) * 100)
        .collect();
    let recordings = [vec![0; RATE * 3], wave(RATE * 3, 50, 9_000), loud];
    for recording in recordings {
        assert_eq!(encode(&recording).unwrap().len(), 24_000);
        let shorter = &recording[..=RATE * 2];
        assert_eq!(encode(shorter).unwrap().len(), 24_000, "whole seconds");
    }
}

/// An attack: crash the app with a recording that nobody recorded.
#[test]
fn every_content_can_be_played() {
    for bytes in [vec![0x77; 8_000], vec![0xff; 8_000], noise(80_000)] {
        let samples = decode(&bytes).unwrap();
        assert_eq!(samples.len(), bytes.len() * 2);
    }
}

#[test]
fn wrong_lengths_are_refused() {
    let longest = MAX_SECONDS * 8_000;
    for length in [0, 1, 7_999, 8_001, longest + 8_000] {
        assert_eq!(decode(&vec![0; length]), None, "{length}");
    }
    assert_eq!(seconds(&vec![0; longest]), Some(MAX_SECONDS));
    assert_eq!(encode(&[]), None);
    assert_eq!(encode(&vec![0; MAX_SECONDS * RATE + 1]), None);
    assert!(encode(&vec![0; MAX_SECONDS * RATE]).is_some());
}

#[test]
fn silence_stays_silent() {
    let after = decode(&encode(&[0; 100]).unwrap()).unwrap();
    assert!(after.iter().all(|sample| sample.unsigned_abs() < 16));
}

#[test]
fn levels_show_where_someone_spoke() {
    let sound = [vec![0; 100], vec![-5_000; 100], vec![10_000; 100]].concat();
    assert_eq!(levels(&sound, 3), [0, 50, 100]);
    assert_eq!(levels(&[0; 10], 2), [0, 0]);
    assert_eq!(levels(&[], 5), []);
    assert_eq!(levels(&[i16::MIN; 4], 2), [100, 100]);
}
