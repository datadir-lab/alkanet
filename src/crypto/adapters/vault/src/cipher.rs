// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! AES-256-GCM-SIV (RFC 8452). If random nonces ever repeat, it shows only that two contents are equal.

use aes_gcm_siv::aead::{Aead, KeyInit, Payload};
use aes_gcm_siv::{Aes256GcmSiv, Nonce};
use alkanet_crypto_core::{CryptoError, Random};
use zeroize::Zeroizing;

const NONCE: usize = 12;

/// Erased from memory when dropped.
pub type Key = Zeroizing<[u8; 32]>;

pub fn new_key(random: &mut dyn Random) -> Key {
    let mut key = Key::default();
    random.fill(&mut *key);
    key
}

/// Encrypts `content`. `place` is not secret, and must be the same when opening.
pub fn seal(
    key: &Key,
    place: &[u8],
    content: &[u8],
    random: &mut dyn Random,
) -> Result<Vec<u8>, CryptoError> {
    let mut nonce = [0; NONCE];
    random.fill(&mut nonce);
    let payload = Payload {
        msg: content,
        aad: place,
    };
    let sealed = cipher(key)?.encrypt(&Nonce::from(nonce), payload);
    let sealed = sealed.map_err(|_| CryptoError::Invalid)?;
    Ok([nonce.as_slice(), &sealed].concat())
}

pub fn open(key: &Key, place: &[u8], sealed: &[u8]) -> Result<Vec<u8>, CryptoError> {
    let (nonce, sealed) = sealed.split_first_chunk().ok_or(CryptoError::Invalid)?;
    let nonce: [u8; NONCE] = *nonce;
    let payload = Payload {
        msg: sealed,
        aad: place,
    };
    let content = cipher(key)?.decrypt(&Nonce::from(nonce), payload);
    content.map_err(|_| CryptoError::Invalid)
}

fn cipher(key: &Key) -> Result<Aes256GcmSiv, CryptoError> {
    Aes256GcmSiv::new_from_slice(key.as_slice()).map_err(|_| CryptoError::Invalid)
}
