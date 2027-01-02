// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Real signatures, made from a number so that the attacks can be repeated.

use alkanet_crypto_core::{
    AccountKey, CryptoError, Identity, IdentitySigner, PHRASE_SECRET, PhraseCheck, PhraseKey,
    PublicKey, Random, Secret, Signer, Verifier,
};
use alkanet_crypto_signal::{SignalSessions, Signatures, SigningKey};

pub const STORIES: u64 = 8;
pub const TRIES: usize = 10;
pub const STEP: usize = 61;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key(pub u8);

struct Same(u8);

impl Random for Same {
    fn fill(&mut self, bytes: &mut [u8]) {
        bytes.fill(self.0);
    }
}

impl Key {
    fn signing(self) -> SigningKey {
        SigningKey::create(&mut Same(self.0))
    }

    fn sessions(self) -> SignalSessions {
        SignalSessions::new(&mut Same(self.0))
    }
}

impl Signer for Key {
    fn public(&self) -> PublicKey {
        self.signing().public()
    }

    fn sign(&self, statement: &[u8], random: &mut dyn Random) -> Vec<u8> {
        self.signing().sign(statement, random)
    }
}

impl IdentitySigner for Key {
    fn identity(&self) -> Identity {
        self.sessions().identity()
    }

    fn sign_as_identity(&self, statement: &[u8], random: &mut dyn Random) -> Vec<u8> {
        self.sessions().sign_as_identity(statement, random)
    }
}

/// The key is saved as its number, so that the attacks on [`alkanet_identity_core::Own`] can be repeated.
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

/// Also a number: the first byte of the phrase.
impl PhraseKey for Key {
    fn from_phrase(secret: &[u8; PHRASE_SECRET]) -> Self {
        Self(secret[0])
    }
}

pub struct Checker;

impl PhraseCheck for Checker {
    fn check(&self, secret: &[u8; PHRASE_SECRET]) -> u32 {
        Signatures.check(secret)
    }
}

impl Verifier for Checker {
    fn is_signed(&self, by: &PublicKey, statement: &[u8], signature: &[u8]) -> bool {
        Signatures.is_signed(by, statement, signature)
    }

    fn is_signed_by_identity(&self, by: Identity, statement: &[u8], signature: &[u8]) -> bool {
        Signatures.is_signed_by_identity(by, statement, signature)
    }
}
