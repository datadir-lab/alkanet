// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Requests to relays, see ADR-0027.
//!
//! A request is encrypted to the relay's key with HPKE (RFC 9180), and brings a new random key. The answer is
//! encrypted with that key and AES-256-GCM, much like in Oblivious HTTP (RFC 9458).

use crate::random::Source;
use crate::sessions::SignalSessions;
use alkanet_crypto_core::{AnswerKey, CryptoError, Random, RelayKey, RequestSealer};
use libsignal_protocol::{KeyPair, PrivateKey, PublicKey};
use signal_crypto::{
    Aes256GcmDecryption, Aes256GcmEncryption, SimpleHpkeReceiver, SimpleHpkeSender,
};
use zeroize::Zeroizing;

/// Version and algorithms.
const SUITE: u8 = 1;
const REQUEST: &[u8] = b"Alkanet relay request 1";
const ANSWER: &[u8] = b"Alkanet relay answer 1";
const NONCE: usize = Aes256GcmEncryption::NONCE_SIZE;
const TAG: usize = Aes256GcmEncryption::TAG_SIZE;

/// Seals requests. It has no keys of its own.
#[derive(Clone, Copy, Debug, Default)]
pub struct Requests;

impl RequestSealer for Requests {
    fn seal_request(
        &self,
        relay: RelayKey,
        request: &[u8],
        random: &mut dyn Random,
    ) -> Result<(Vec<u8>, AnswerKey), CryptoError> {
        let relay = PublicKey::from_djb_public_key_bytes(&relay.0);
        let relay = relay.map_err(|_| CryptoError::Invalid)?;
        let mut key = AnswerKey([0; 32]);
        random.fill(&mut key.0);
        let inside = Zeroizing::new([&key.0, request].concat());
        let sealed = relay.seal(REQUEST, &[SUITE], &inside);
        let sealed = sealed.map_err(|_| CryptoError::Invalid)?;
        Ok(([&[SUITE], sealed.as_slice()].concat(), key))
    }

    fn open_answer(&self, key: &AnswerKey, sealed: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let [SUITE, rest @ ..] = sealed else {
            return Err(CryptoError::Invalid);
        };
        let (nonce, rest) = rest.split_at_checked(NONCE).ok_or(CryptoError::Invalid)?;
        let length = rest.len().checked_sub(TAG).ok_or(CryptoError::Invalid)?;
        let (sealed, tag) = rest.split_at(length);
        let mut answer = sealed.to_vec();
        let opening = Aes256GcmDecryption::new(&key.0, nonce, ANSWER);
        let mut opening = opening.map_err(|_| CryptoError::Invalid)?;
        opening.decrypt(&mut answer);
        let checked = opening.verify_tag(tag);
        checked.map_err(|_| CryptoError::Invalid)?;
        Ok(answer)
    }
}

impl RequestSealer for SignalSessions {
    fn seal_request(
        &self,
        relay: RelayKey,
        request: &[u8],
        random: &mut dyn Random,
    ) -> Result<(Vec<u8>, AnswerKey), CryptoError> {
        Requests.seal_request(relay, request, random)
    }

    fn open_answer(&self, key: &AnswerKey, sealed: &[u8]) -> Result<Vec<u8>, CryptoError> {
        Requests.open_answer(key, sealed)
    }
}

/// The private key of a relay. Whoever has it can read all requests to this relay, also earlier ones.
pub struct RelayIdentity {
    private: PrivateKey,
    public: RelayKey,
}

impl RelayIdentity {
    pub fn create(random: &mut dyn Random) -> Self {
        Self::with(KeyPair::generate(&mut Source(random)).private_key)
    }

    /// # Errors
    /// If this is not a private key.
    pub fn restore(saved: &[u8; 32]) -> Result<Self, CryptoError> {
        let private = PrivateKey::deserialize(saved).map_err(|_| CryptoError::Invalid)?;
        Ok(Self::with(private))
    }

    fn with(private: PrivateKey) -> Self {
        let public = private.public_key().expect("every key has a public one");
        let bytes = public.public_key_bytes().try_into();
        let public = RelayKey(bytes.expect("Curve25519 keys have 32 bytes"));
        Self { private, public }
    }

    /// The private key, to be kept secret.
    ///
    /// # Panics
    /// Never, because private keys have 32 bytes.
    #[must_use]
    pub fn save(&self) -> Zeroizing<[u8; 32]> {
        let bytes = self.private.serialize().try_into();
        Zeroizing::new(bytes.expect("Curve25519 keys have 32 bytes"))
    }

    #[must_use]
    pub const fn public(&self) -> RelayKey {
        self.public
    }

    /// Opens a request, lets `respond` answer it, and seals the answer.
    ///
    /// # Errors
    /// If the request was not made for this relay, or was changed. Then `respond` is not called, and nothing
    /// should be answered.
    pub fn answer(
        &self,
        sealed: &[u8],
        random: &mut dyn Random,
        respond: impl FnOnce(&[u8]) -> Vec<u8>,
    ) -> Result<Vec<u8>, CryptoError> {
        let [SUITE, sealed @ ..] = sealed else {
            return Err(CryptoError::Invalid);
        };
        let inside = self.private.open(REQUEST, &[SUITE], sealed);
        let inside = Zeroizing::new(inside.map_err(|_| CryptoError::Invalid)?);
        let opened = inside.split_first_chunk::<32>();
        let (key, request) = opened.ok_or(CryptoError::Invalid)?;
        let mut answer = respond(request);
        // Someone can repeat a request, so one key may seal several answers. Their numbers must differ then.
        let mut nonce = [0; NONCE];
        random.fill(&mut nonce);
        let sealing = Aes256GcmEncryption::new(key, &nonce, ANSWER);
        let mut sealing = sealing.map_err(|_| CryptoError::Invalid)?;
        sealing.encrypt(&mut answer);
        let tag = sealing.compute_tag();
        Ok([&[SUITE], nonce.as_slice(), &answer, &tag].concat())
    }
}
