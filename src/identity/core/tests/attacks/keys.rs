// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Pretended signatures. `tests/e2e/tests/attacks` runs the same attacks with real ones.

use alkanet_crypto_core::{
    AccountKey, CryptoError, Identity, IdentitySigner, PublicKey, Random, Secret, Signer, Verifier,
};

/// How much the attacks try. Real signatures are much slower.
pub const STORIES: u64 = 200;
pub const TRIES: usize = 300;
/// Every how many bytes one is changed.
pub const STEP: usize = 1;

/// A key pair without real cryptography. The signature repeats the statement, so any change is noticed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key(pub u8);

fn signature(kind: u8, key: u8, statement: &[u8]) -> Vec<u8> {
    [&[kind, key], statement].concat()
}

impl Signer for Key {
    fn public(&self) -> PublicKey {
        PublicKey(vec![self.0; 4])
    }

    fn sign(&self, statement: &[u8], _: &mut dyn Random) -> Vec<u8> {
        signature(1, self.0, statement)
    }
}

impl IdentitySigner for Key {
    fn identity(&self) -> Identity {
        Identity([self.0; 33])
    }

    fn sign_as_identity(&self, statement: &[u8], _: &mut dyn Random) -> Vec<u8> {
        signature(2, self.0, statement)
    }
}

impl AccountKey for Key {
    fn create(random: &mut dyn Random) -> Self {
        let mut byte = [0];
        random.fill(&mut byte);
        Self(byte[0])
    }

    fn save(&self) -> Secret {
        Secret::new(vec![self.0])
    }

    fn restore(saved: &[u8]) -> Result<Self, CryptoError> {
        match saved {
            [byte] => Ok(Self(*byte)),
            _ => Err(CryptoError::Invalid),
        }
    }
}

pub struct Checker;

impl Verifier for Checker {
    fn is_signed(&self, by: &PublicKey, statement: &[u8], found: &[u8]) -> bool {
        by.0.len() == 4
            && by.0.iter().all(|byte| *byte == by.0[0])
            && found == signature(1, by.0[0], statement)
    }

    fn is_signed_by_identity(&self, by: Identity, statement: &[u8], found: &[u8]) -> bool {
        by.0 == [by.0[0]; 33] && found == signature(2, by.0[0], statement)
    }
}
