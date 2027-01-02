// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Our own account as bytes, and back.

use crate::own::{Own, Role};
use crate::phrase::Phrase;
use crate::statement::Proof;
use crate::written::Recovery;
use alkanet_crypto_core::{CryptoError, Identity, PHRASE_SECRET, PhraseCheck, PhraseKey, Secret};
use alloc::vec::Vec;

/// An account as bytes. The keys are private, and only a [`alkanet_crypto_core::Vault`] may keep them.
pub struct SavedAccount<K, P = K> {
    /// A random recovery key from before there were phrases, or empty.
    pub recovery: K,
    /// The 16 bytes of a phrase that is not written down yet, or empty. Never the key it makes: a key cannot
    /// be shown as words again.
    pub phrase: K,
    pub main: K,
    pub proof: P,
}

impl<K: PhraseKey> Own<K> {
    /// Another own device saves no keys: `recovery`, `phrase` and `main` are empty. So is everything but `main`
    /// once the phrase is written down.
    pub fn save(&self) -> SavedAccount<Secret, Vec<u8>> {
        let empty = || Secret::new(Vec::new());
        let (mut recovery, mut phrase, mut main) = (empty(), empty(), empty());
        if let Role::Main {
            recovery: held,
            main: key,
        } = &self.role
        {
            main = key.save();
            match held {
                Recovery::Random(key) => recovery = key.save(),
                Recovery::Phrase { phrase: words, .. } => {
                    phrase = Secret::copy_from(words.secret());
                }
                Recovery::Written => {}
            }
        }
        SavedAccount {
            recovery,
            phrase,
            main,
            proof: self.proof.encode(),
        }
    }

    /// Reads what [`Own::save`] wrote, on the device with this identity. `checker` reads a phrase back.
    ///
    /// # Errors
    /// If it is damaged, or the parts do not belong together.
    pub fn restore(
        saved: &SavedAccount<&[u8]>,
        device: Identity,
        checker: &impl PhraseCheck,
    ) -> Result<Self, CryptoError> {
        let proof = Proof::decode(saved.proof).map_err(|_| CryptoError::Invalid)?;
        if saved.recovery.is_empty() && saved.phrase.is_empty() && saved.main.is_empty() {
            return Self::member(proof, device);
        }
        let main = K::restore(saved.main)?;
        let recovery: Recovery<K> = recovery(saved, checker)?;
        let last = proof.terms.last().ok_or(CryptoError::Invalid)?;
        let recovery_fits = recovery
            .key()
            .is_none_or(|key| last.recovery == key.public());
        if !recovery_fits || last.main != main.public() || !proof.list.has(device) {
            return Err(CryptoError::Invalid);
        }
        Ok(Self {
            role: Role::Main { recovery, main },
            proof,
        })
    }
}

fn recovery<K: PhraseKey>(
    saved: &SavedAccount<&[u8]>,
    checker: &impl PhraseCheck,
) -> Result<Recovery<K>, CryptoError> {
    match (saved.recovery.is_empty(), saved.phrase.is_empty()) {
        (true, true) => Ok(Recovery::Written),
        (false, true) => Ok(Recovery::Random(K::restore(saved.recovery)?)),
        (true, false) => {
            let secret: &[u8; PHRASE_SECRET] =
                saved.phrase.try_into().map_err(|_| CryptoError::Invalid)?;
            let phrase = Phrase::from_secret(secret, checker);
            let key = phrase.key();
            Ok(Recovery::Phrase {
                phrase,
                key,
                asked: None,
            })
        }
        (false, false) => Err(CryptoError::Invalid),
    }
}
