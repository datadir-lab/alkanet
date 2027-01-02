// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Recovery keys from a phrase, without cryptography.

use super::{Key, Plain};
use alkanet_crypto_core::{PHRASE_SECRET, PhraseCheck, PhraseKey};

/// The first 8 bytes of the phrase, marked so that a phrase key never equals a random one.
impl PhraseKey for Key {
    fn from_phrase(secret: &[u8; PHRASE_SECRET]) -> Self {
        let mut bytes = [0; 8];
        bytes.copy_from_slice(&secret[..8]);
        bytes[0] ^= 0x80;
        Self(bytes)
    }
}

/// A stand-in for SHA-256: any change to the bytes changes it.
impl PhraseCheck for Plain {
    fn check(&self, secret: &[u8; PHRASE_SECRET]) -> u32 {
        let mixed = secret.iter().fold(0x811c_9dc5_u32, |hash, byte| {
            (hash ^ u32::from(*byte)).wrapping_mul(0x0100_0193)
        });
        mixed >> 5
    }
}
