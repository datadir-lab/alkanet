// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Protects requests to relays from everyone on the way, see ADR-0027.
//!
//! An [`AnswerKey`] cannot be cloned, compared or printed with `{}` (ADR-0063):
//!
//! ```compile_fail
//! let key = alkanet_crypto_core::AnswerKey::new([7; 32]);
//! let copy = key.clone();
//! ```
//!
//! ```compile_fail
//! let key = alkanet_crypto_core::AnswerKey::new([7; 32]);
//! let same = key == alkanet_crypto_core::AnswerKey::new([7; 32]);
//! ```
//!
//! ```compile_fail
//! let key = alkanet_crypto_core::AnswerKey::new([7; 32]);
//! let text = format!("{key}");
//! ```
//!
//! ```compile_fail
//! let key = alkanet_crypto_core::AnswerKey::new([7; 32]);
//! let bytes = key.0;
//! ```

use crate::{CryptoError, Random};
use alloc::vec::Vec;
use core::fmt;
use zeroize::Zeroizing;

/// The public key of a relay. It is part of the relay's address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RelayKey(pub [u8; 32]);

/// Opens the answer to one request. Only we and the relay know it. It is erased when dropped.
pub struct AnswerKey(Zeroizing<[u8; 32]>);

impl AnswerKey {
    #[must_use]
    pub fn new(bytes: [u8; 32]) -> Self {
        Self(Zeroizing::new(bytes))
    }

    /// A new random key.
    pub fn random(random: &mut dyn Random) -> Self {
        let mut key = Self::new([0; 32]);
        random.fill(&mut *key.0);
        key
    }

    /// The secret bytes. Do not keep, print or compare them.
    #[must_use]
    pub fn expose(&self) -> &[u8; 32] {
        &self.0
    }
}

impl fmt::Debug for AnswerKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("AnswerKey(..)")
    }
}

/// The side that asks. It stays anonymous: a request does not say who made it.
pub trait RequestSealer {
    /// Encrypts a request for one relay, with a new key for the answer inside.
    ///
    /// # Errors
    /// If the relay's key is not one.
    fn seal_request(
        &self,
        relay: RelayKey,
        request: &[u8],
        random: &mut dyn Random,
    ) -> Result<(Vec<u8>, AnswerKey), CryptoError>;

    /// # Errors
    /// If this is not the relay's answer to the request that `key` belongs to.
    fn open_answer(&self, key: &AnswerKey, sealed: &[u8]) -> Result<Vec<u8>, CryptoError>;
}
