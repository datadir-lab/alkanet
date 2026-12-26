// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Turns a passphrase into a key with Argon2id (RFC 9106).

use crate::cipher::Key;
use alkanet_crypto_core::CryptoError;
use argon2::{Algorithm, Argon2, Params, Version};

/// The fewest characters of a new passphrase.
pub const MIN_PASSPHRASE: usize = 12;
/// A damaged file must not make us use all memory, or run for hours.
const MOST: Cost = Cost {
    memory: 1 << 20,
    passes: 16,
    lanes: 16,
};

/// How much work each guess of a passphrase costs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cost {
    /// In KiB.
    pub memory: u32,
    pub passes: u32,
    pub lanes: u32,
}

impl Cost {
    /// What RFC 9106 recommends for devices without 2 GiB to spare. Everything except tests uses this.
    pub const STANDARD: Self = Self {
        memory: 1 << 16,
        passes: 3,
        lanes: 4,
    };

    const fn is_sane(self) -> bool {
        self.memory <= MOST.memory && self.passes <= MOST.passes && self.lanes <= MOST.lanes
    }
}

pub fn is_long_enough(passphrase: &str) -> bool {
    passphrase.chars().count() >= MIN_PASSPHRASE
}

pub fn derive(passphrase: &str, salt: [u8; 16], cost: Cost) -> Result<Key, CryptoError> {
    if !cost.is_sane() {
        return Err(CryptoError::Invalid);
    }
    let mut key = Key::default();
    Params::new(cost.memory, cost.passes, cost.lanes, Some(key.len()))
        .map(|params| Argon2::new(Algorithm::Argon2id, Version::V0x13, params))
        .and_then(|argon| argon.hash_password_into(passphrase.as_bytes(), &salt, &mut *key))
        .map_err(|_| CryptoError::Invalid)?;
    Ok(key)
}
