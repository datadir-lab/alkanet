// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Signatures for statements about accounts. Messages are never signed.

use crate::Identity;
use alloc::vec::Vec;
use core::fmt;

/// Checks statements about an account.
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

    fn sign(&self, statement: &[u8]) -> Vec<u8>;
}

/// The private keys of one device: one for statements, and the identity of its sessions.
pub trait DeviceSigner: Signer {
    fn identity(&self) -> Identity;

    fn sign_as_identity(&self, statement: &[u8]) -> Vec<u8>;
}

/// Checks signatures. It must refuse anything that is not exactly right, and never panic.
pub trait Verifier {
    fn is_signed(&self, by: &PublicKey, statement: &[u8], signature: &[u8]) -> bool;

    fn is_signed_by_identity(&self, by: Identity, statement: &[u8], signature: &[u8]) -> bool;
}
