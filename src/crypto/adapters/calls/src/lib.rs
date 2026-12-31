// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The keys of one call, see ADR-0061. HKDF-SHA256 (RFC 5869) turns the two secrets from the chat into one key
//! for each direction, and AES-256-GCM-SIV (RFC 8452) seals each frame with its counter as the nonce. If a
//! counter were ever used twice, GCM-SIV shows only that two frames were equal.

use aes_gcm_siv::aead::{Aead, KeyInit, Payload};
use aes_gcm_siv::{Aes256GcmSiv, Nonce};
use alkanet_crypto_core::{CALL_SECRET, CryptoError, FrameOpener, FrameSealer, Side};
use hkdf::Hkdf;
use sha2::Sha256;
use zeroize::Zeroizing;

const SALT: &[u8] = b"alkanet call v1";
const CALLER_SENDS: &[u8] = b"caller to callee";
const CALLEE_SENDS: &[u8] = b"callee to caller";

/// Seals what we send. The key is erased from memory when the call ends.
pub struct Sending(Aes256GcmSiv);

/// Opens what the other side sends. The key is erased from memory when the call ends.
pub struct Receiving(Aes256GcmSiv);

/// The two keys of one call for `side`. `offer` is the caller's secret, `answer` the other side's.
///
/// # Errors
/// If the keys cannot be made.
pub fn call_keys(
    offer: &[u8; CALL_SECRET],
    answer: &[u8; CALL_SECRET],
    side: Side,
) -> Result<(Sending, Receiving), CryptoError> {
    let secret = Zeroizing::new([offer.as_slice(), answer].concat());
    let keys = Hkdf::<Sha256>::new(Some(SALT), &secret);
    let (send, receive) = match side {
        Side::Caller => (CALLER_SENDS, CALLEE_SENDS),
        Side::Callee => (CALLEE_SENDS, CALLER_SENDS),
    };
    Ok((
        Sending(cipher(&keys, send)?),
        Receiving(cipher(&keys, receive)?),
    ))
}

fn cipher(keys: &Hkdf<Sha256>, direction: &[u8]) -> Result<Aes256GcmSiv, CryptoError> {
    let mut key = Zeroizing::new([0; 32]);
    keys.expand(direction, key.as_mut_slice())
        .map_err(|_| CryptoError::Invalid)?;
    Aes256GcmSiv::new_from_slice(key.as_slice()).map_err(|_| CryptoError::Invalid)
}

/// The counter, in the last eight of twelve bytes.
fn nonce(counter: u64) -> Nonce {
    let mut nonce = [0; 12];
    nonce[4..].copy_from_slice(&counter.to_be_bytes());
    Nonce::from(nonce)
}

impl FrameSealer for Sending {
    fn seal(&self, counter: u64, frame: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let place = counter.to_be_bytes();
        let payload = Payload {
            msg: frame,
            aad: &place,
        };
        let sealed = self.0.encrypt(&nonce(counter), payload);
        sealed.map_err(|_| CryptoError::Invalid)
    }
}

impl FrameOpener for Receiving {
    fn open(&self, counter: u64, sealed: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let place = counter.to_be_bytes();
        let payload = Payload {
            msg: sealed,
            aad: &place,
        };
        let frame = self.0.decrypt(&nonce(counter), payload);
        frame.map_err(|_| CryptoError::Invalid)
    }
}
