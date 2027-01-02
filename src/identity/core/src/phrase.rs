// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The recovery phrase: 128 random bits and a checksum, written as 12 words. See ADR-0068 and
//! `docs/protocol/recovery-phrase.md`.

use alkanet_crypto_core::{PHRASE_SECRET, PhraseCheck, PhraseKey, Random};
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;
use zeroize::{Zeroize, Zeroizing};

/// The EFF large word list, 7776 words, one per line. Licence: `eff_large_wordlist.licence.txt`.
const WORDS: &str = include_str!("eff_large_wordlist.txt");
const BASE: u32 = 7776;
/// Always this many: 7776 to the 12th is more than 2 to the 155th.
pub const PHRASE_WORDS: usize = 12;
const CHECK_BITS: u32 = 27;

/// The phrase of an account. It prints nothing and is erased when dropped.
pub struct Phrase {
    secret: Zeroizing<[u8; PHRASE_SECRET]>,
    check: u32,
}

/// Why a text is not a phrase. It never repeats a word, so that it may be logged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhraseError {
    /// There are not 12 words. How many there are.
    Count(usize),
    /// The word at this position, from 1, is not on the list.
    Unknown(usize),
    /// The words give a number too large for a phrase.
    TooLarge,
    /// A word is wrong, or two are swapped.
    Check,
}

impl fmt::Debug for Phrase {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Phrase(hidden)")
    }
}

/// The number the words write: 160 bits, the most significant part first.
struct Number([u32; 5]);

impl Drop for Number {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

impl Number {
    fn multiply_add(&mut self, factor: u32, add: u32) {
        let mut carry = u64::from(add);
        for part in self.0.iter_mut().rev() {
            let wide = u64::from(*part) * u64::from(factor) + carry;
            *part = low(wide);
            carry = wide >> 32;
        }
    }

    /// Divides in place and returns the rest.
    fn divide(&mut self, divisor: u32) -> u32 {
        let mut rest = 0_u64;
        for part in &mut self.0 {
            let wide = (rest << 32) | u64::from(*part);
            *part = low(wide / u64::from(divisor));
            rest = wide % u64::from(divisor);
        }
        low(rest)
    }
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "keeps the low 32 bits on purpose"
)]
fn low(wide: u64) -> u32 {
    wide as u32
}

impl Phrase {
    /// A new phrase from 128 random bits. Nobody can choose the words.
    pub fn create(random: &mut dyn Random, checker: &impl PhraseCheck) -> Self {
        let mut secret = Zeroizing::new([0; PHRASE_SECRET]);
        random.fill(&mut *secret);
        let check = checker.check(&secret);
        Self { secret, check }
    }

    /// Reads the words back. Case and the spaces, tabs or line breaks between the words do not matter;
    /// nothing else is guessed or corrected.
    ///
    /// # Errors
    /// If it is not exactly 12 words from the list that write a phrase with a valid checksum.
    pub fn read(text: &str, checker: &impl PhraseCheck) -> Result<Self, PhraseError> {
        let count = text.split_whitespace().count();
        if count != PHRASE_WORDS {
            return Err(PhraseError::Count(count));
        }
        let list: Vec<&str> = WORDS.lines().collect();
        let mut number = Number([0; 5]);
        for (position, word) in text.split_whitespace().enumerate() {
            let word = Zeroizing::new(word.to_ascii_lowercase());
            let digit = list
                .binary_search(&word.as_str())
                .map_err(|_| PhraseError::Unknown(position + 1))?;
            number.multiply_add(
                BASE,
                u32::try_from(digit).map_err(|_| PhraseError::TooLarge)?,
            );
        }
        if number.0[0] >> CHECK_BITS != 0 {
            return Err(PhraseError::TooLarge);
        }
        let check = number.divide(1 << CHECK_BITS);
        let mut secret = Zeroizing::new([0; PHRASE_SECRET]);
        for (bytes, part) in secret.as_chunks_mut::<4>().0.iter_mut().zip(&number.0[1..]) {
            bytes.copy_from_slice(&part.to_be_bytes());
        }
        if checker.check(&secret) != check {
            return Err(PhraseError::Check);
        }
        Ok(Self { secret, check })
    }

    /// The 12 words, separated by single spaces. The only way to see them.
    #[must_use]
    pub fn words(&self) -> Zeroizing<String> {
        let mut number = Number([0; 5]);
        for byte in self.secret.iter() {
            number.multiply_add(256, u32::from(*byte));
        }
        number.multiply_add(1 << CHECK_BITS, self.check);
        let mut digits = Zeroizing::new([0_u32; PHRASE_WORDS]);
        for digit in digits.iter_mut().rev() {
            *digit = number.divide(BASE);
        }
        let list: Vec<&str> = WORDS.lines().collect();
        let mut words = Zeroizing::new(String::with_capacity(PHRASE_WORDS * 10));
        for (index, digit) in digits.iter().enumerate() {
            if index > 0 {
                words.push(' ');
            }
            words.push_str(list.get(*digit as usize).copied().unwrap_or_default());
        }
        words
    }

    /// The 16 bytes that the words write, for the sealed recovery part while the words are not written down.
    /// They are as secret as the key they make.
    pub(crate) fn secret(&self) -> &[u8; PHRASE_SECRET] {
        &self.secret
    }

    /// Reads what [`Phrase::secret`] gave.
    pub(crate) fn from_secret(secret: &[u8; PHRASE_SECRET], checker: &impl PhraseCheck) -> Self {
        let secret = Zeroizing::new(*secret);
        let check = checker.check(&secret);
        Self { secret, check }
    }

    /// The recovery key of the account. The same phrase always gives the same key.
    #[must_use]
    pub fn key<K: PhraseKey>(&self) -> K {
        K::from_phrase(&self.secret)
    }
}
