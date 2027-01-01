// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The recovery phrase: how it is written, read and refused (T45, ADR-0068). The real checksum and key are
//! tested with fixed vectors in `src/crypto/adapters/signal/tests/phrase.rs`.

use alkanet_crypto_core::{PhraseCheck, Random};
use alkanet_identity_core::{PHRASE_WORDS, Phrase, PhraseError};
use test_support::random::Random as Seeded;

/// A stand-in for SHA-256 that is enough to test the format: any change to the bytes changes it.
struct Mixer;

impl PhraseCheck for Mixer {
    fn check(&self, secret: &[u8; 16]) -> u32 {
        let mixed = secret.iter().fold(0x811c_9dc5_u32, |hash, byte| {
            (hash ^ u32::from(*byte)).wrapping_mul(0x0100_0193)
        });
        mixed >> 5
    }
}

struct Source(Seeded);

impl Random for Source {
    fn fill(&mut self, bytes: &mut [u8]) {
        self.0.fill(bytes);
    }
}

/// The same byte everywhere, like a broken generator.
struct Fixed(u8);

impl Random for Fixed {
    fn fill(&mut self, bytes: &mut [u8]) {
        bytes.fill(self.0);
    }
}

fn words(seed: u64) -> String {
    let phrase = Phrase::create(&mut Source(Seeded::new(seed)), &Mixer);
    phrase.words().to_string()
}

fn replace(words: &str, position: usize, with: &str) -> String {
    let mut list: Vec<&str> = words.split(' ').collect();
    list[position] = with;
    list.join(" ")
}

#[test]
fn every_phrase_is_read_back_the_same() {
    for seed in 0..500 {
        let written = words(seed);
        assert_eq!(written.split(' ').count(), PHRASE_WORDS);
        let read = Phrase::read(&written, &Mixer).unwrap();
        assert_eq!(*read.words(), written, "seed {seed}");
    }
}

#[test]
fn the_smallest_and_largest_secrets_fit_in_12_words() {
    for byte in [0x00, 0xff] {
        let written = Phrase::create(&mut Fixed(byte), &Mixer).words().to_string();
        assert_eq!(written.split(' ').count(), PHRASE_WORDS);
        assert_eq!(*Phrase::read(&written, &Mixer).unwrap().words(), written);
    }
    let zero = Phrase::create(&mut Fixed(0), &Mixer).words().to_string();
    assert!(zero.starts_with("abacus abacus abacus abacus abacus"));
}

#[test]
fn case_and_spaces_between_words_do_not_matter() {
    let written = words(1);
    let list: Vec<&str> = written.split(' ').collect();
    let messy = format!(
        "  {}\t{}\n{}\r\n{}   {}",
        list[0].to_uppercase(),
        list[1],
        list[2..6].join(" "),
        list[6..11].join("\t"),
        list[11].to_uppercase()
    );
    assert_eq!(*Phrase::read(&messy, &Mixer).unwrap().words(), written);
}

#[test]
fn a_phrase_needs_exactly_12_words() {
    let written = words(2);
    let short = written.rsplit_once(' ').unwrap().0;
    assert_eq!(
        Phrase::read(short, &Mixer).unwrap_err(),
        PhraseError::Count(11)
    );
    let long = format!("{written} abacus");
    assert_eq!(
        Phrase::read(&long, &Mixer).unwrap_err(),
        PhraseError::Count(13)
    );
    assert_eq!(Phrase::read("", &Mixer).unwrap_err(), PhraseError::Count(0));
}

#[test]
fn an_unknown_word_is_named_by_its_position_only() {
    let written = words(3);
    for (position, wrong) in [(0, "zzz"), (4, "abacu"), (11, "abacus-")] {
        let error = Phrase::read(&replace(&written, position, wrong), &Mixer).unwrap_err();
        assert_eq!(error, PhraseError::Unknown(position + 1));
        assert!(!format!("{error:?}").contains(wrong));
    }
    let accented = replace(&written, 7, "café");
    assert_eq!(
        Phrase::read(&accented, &Mixer).unwrap_err(),
        PhraseError::Unknown(8)
    );
}

#[test]
fn nothing_is_corrected() {
    let written = words(4);
    let first = written.split(' ').next().unwrap();
    let joined = written.replacen(' ', "-", 1);
    assert!(Phrase::read(&joined, &Mixer).is_err());
    let doubled = replace(&written, 0, &format!("{first}{first}"));
    assert!(Phrase::read(&doubled, &Mixer).is_err());
}

#[test]
fn a_number_above_155_bits_is_refused() {
    let largest = ["zoom"; PHRASE_WORDS].join(" ");
    assert_eq!(
        Phrase::read(&largest, &Mixer).unwrap_err(),
        PhraseError::TooLarge
    );
}

#[test]
fn a_wrong_or_swapped_word_fails_the_checksum() {
    let mut refused = 0;
    for seed in 0..200 {
        let written = words(seed);
        let list: Vec<&str> = written.split(' ').collect();
        let other = if list[5] == "acorn" { "acid" } else { "acorn" };
        let mut swapped = list.clone();
        swapped.swap(2, 9);
        for changed in [replace(&written, 5, other), swapped.join(" ")] {
            if changed != written {
                let error = Phrase::read(&changed, &Mixer).unwrap_err();
                assert!(matches!(error, PhraseError::Check | PhraseError::TooLarge));
                refused += 1;
            }
        }
    }
    assert!(refused >= 200);
}

/// T45: the words come only from the random source. There is no way to pass chosen words or bytes.
#[test]
fn the_phrase_comes_from_the_random_source() {
    assert_ne!(words(5), words(6));
    assert_eq!(words(5), words(5));
}

#[test]
fn the_phrase_never_prints_its_words() {
    let phrase = Phrase::create(&mut Source(Seeded::new(7)), &Mixer);
    let printed = format!("{phrase:?}");
    assert_eq!(printed, "Phrase(hidden)");
    for word in phrase.words().split(' ') {
        assert!(!printed.contains(word));
    }
}
