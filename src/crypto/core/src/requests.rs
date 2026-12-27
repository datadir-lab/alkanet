// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Protects requests to relays from everyone on the way, see ADR-0027.

use crate::{CryptoError, Random};
use alloc::vec::Vec;
use core::fmt;

/// The public key of a relay. It is part of the relay's address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RelayKey(pub [u8; 32]);

/// Opens the answer to one request. Only we and the relay know it.
#[derive(Clone, PartialEq, Eq)]
pub struct AnswerKey(pub [u8; 32]);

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
