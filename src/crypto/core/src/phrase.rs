// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What a recovery phrase stands for. The format: `docs/protocol/recovery-phrase.md`, ADR-0068.

use crate::AccountKey;

/// The random bytes that a recovery phrase writes down: 128 bits.
pub const PHRASE_SECRET: usize = 16;

/// The checksum of a recovery phrase.
pub trait PhraseCheck {
    /// The first 27 bits of SHA-256 over the label `"Alkanet phrase check 1"` and the secret, in the low bits.
    fn check(&self, secret: &[u8; PHRASE_SECRET]) -> u32;
}

/// The recovery key that a phrase gives. The same phrase gives the same key on every device and in every
/// version, because people keep it on paper for years.
pub trait PhraseKey: AccountKey {
    fn from_phrase(secret: &[u8; PHRASE_SECRET]) -> Self;
}
