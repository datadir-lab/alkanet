// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Signatures for statements about accounts. Messages are never signed.

use crate::{CryptoError, Identity, Random, Secret};
use alloc::vec::Vec;
use core::fmt;

/// Checks statements about an account. It is short, and stands for the whole key.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PublicKey(pub Vec<u8>);

impl fmt::Debug for PublicKey {
    /// Shows only the length, so that logs do not identify people.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "PublicKey({} bytes)", self.0.len())
    }
}

/// The private part of a [`PublicKey`].
pub trait Signer {
    fn public(&self) -> PublicKey;

    fn sign(&self, statement: &[u8], random: &mut dyn Random) -> Vec<u8>;
}

/// The private key of an account or a main device.
pub trait AccountKey: Signer + Send + Sized {
    fn create(random: &mut dyn Random) -> Self;

    /// The private key as bytes. Only a [`crate::Vault`] may keep it.
    fn save(&self) -> Secret;

    /// Reads what [`AccountKey::save`] wrote.
    ///
    /// # Errors
    /// If the length is wrong. Any other damage gives another key.
    fn restore(saved: &[u8]) -> Result<Self, CryptoError>;
}

/// The private part of an [`Identity`].
pub trait IdentitySigner {
    fn identity(&self) -> Identity;

    fn sign_as_identity(&self, statement: &[u8], random: &mut dyn Random) -> Vec<u8>;
}

/// Checks signatures. It must refuse anything that is not exactly right, and never panic.
pub trait Verifier {
    fn is_signed(&self, by: &PublicKey, statement: &[u8], signature: &[u8]) -> bool;

    fn is_signed_by_identity(&self, by: Identity, statement: &[u8], signature: &[u8]) -> bool;
}
