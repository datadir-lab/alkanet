// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Sessions without encryption, for testing the rules around them. Anyone can pretend to be any device, as
//! if Curve25519 was broken. Only account keys cannot be pretended.

use alkanet_crypto_core::{
    AccountKey, AnswerKey, CryptoError, Identity, IdentitySigner, Moment, PHRASE_SECRET,
    PhraseCheck, PhraseKey, PublicKey, Random, RelayKey, RequestSealer, Sessions, Signer, Verifier,
};

/// Counts up, so that every key, address and event ID differs.
pub struct Counter(pub u64);

impl Random for Counter {
    fn fill(&mut self, bytes: &mut [u8]) {
        self.0 += 1;
        let number = self.0.to_be_bytes();
        for (byte, digit) in bytes.iter_mut().zip(number.iter().rev().cycle()) {
            *byte = *digit;
        }
    }
}

/// An account key whose signature repeats the statement.
pub struct Key([u8; 8]);

impl Signer for Key {
    fn public(&self) -> PublicKey {
        PublicKey(self.0.to_vec())
    }

    fn sign(&self, statement: &[u8], _: &mut dyn Random) -> Vec<u8> {
        [&self.0, statement].concat()
    }
}

impl AccountKey for Key {
    fn create(random: &mut dyn Random) -> Self {
        let mut bytes = [0; 8];
        random.fill(&mut bytes);
        Self(bytes)
    }

    fn save(&self) -> Vec<u8> {
        self.0.to_vec()
    }

    fn restore(saved: &[u8]) -> Result<Self, CryptoError> {
        saved.try_into().map(Self).map_err(|_| CryptoError::Invalid)
    }
}

/// The first 8 bytes of the phrase, marked so that a phrase key never equals a random one.
impl PhraseKey for Key {
    fn from_phrase(secret: &[u8; PHRASE_SECRET]) -> Self {
        let mut bytes = [0; 8];
        bytes.copy_from_slice(&secret[..8]);
        bytes[0] ^= 0x80;
        Self(bytes)
    }
}

/// Puts the sender in front of the event instead of encrypting it.
pub struct Plain(pub Identity);

impl IdentitySigner for Plain {
    fn identity(&self) -> Identity {
        self.0
    }

    fn sign_as_identity(&self, statement: &[u8], _: &mut dyn Random) -> Vec<u8> {
        [&self.0.0, statement].concat()
    }
}

impl Verifier for Plain {
    fn is_signed(&self, by: &PublicKey, statement: &[u8], signature: &[u8]) -> bool {
        signature == [&by.0, statement].concat()
    }

    fn is_signed_by_identity(&self, by: Identity, statement: &[u8], signature: &[u8]) -> bool {
        signature == [&by.0, statement].concat()
    }
}

/// Puts the key for the answer in front of a request, and repeats it in front of the answer.
impl RequestSealer for Plain {
    fn seal_request(
        &self,
        _: RelayKey,
        request: &[u8],
        random: &mut dyn Random,
    ) -> Result<(Vec<u8>, AnswerKey), CryptoError> {
        let mut key = AnswerKey([0; 32]);
        random.fill(&mut key.0);
        Ok(([&key.0, request].concat(), key))
    }

    fn open_answer(&self, key: &AnswerKey, sealed: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let answer = sealed.strip_prefix(&key.0);
        answer.map(<[u8]>::to_vec).ok_or(CryptoError::Invalid)
    }
}

/// The address of a relay, with a key.
pub fn relay(addresses: &str) -> String {
    alkanet_routes_core::with_key(addresses, [7; 32])
}

/// What a relay reads.
pub fn request(sealed: &[u8]) -> alkanet_relays_core::Request {
    let request = alkanet_relays_core::Request::decode(&sealed[32..]);
    request.expect("requests are valid")
}

/// What a relay answers to this request.
pub fn answer(sealed: &[u8], response: &alkanet_relays_core::Response) -> Vec<u8> {
    [&sealed[..32], &response.encode()].concat()
}

/// A stand-in for SHA-256: any change to the bytes changes it.
impl PhraseCheck for Plain {
    fn check(&self, secret: &[u8; PHRASE_SECRET]) -> u32 {
        let mixed = secret.iter().fold(0x811c_9dc5_u32, |hash, byte| {
            (hash ^ u32::from(*byte)).wrapping_mul(0x0100_0193)
        });
        mixed >> 5
    }
}

impl Sessions for Plain {
    type Key = Key;

    /// The identity, and something that differs for each invite.
    fn publish_keys(&mut self, moment: Moment<'_>) -> Result<Vec<u8>, CryptoError> {
        let mut fresh = [0; 8];
        moment.random.fill(&mut fresh);
        Ok([&self.0.0[..], &fresh].concat())
    }

    fn publish_reusable_keys(&mut self, moment: Moment<'_>) -> Result<Vec<u8>, CryptoError> {
        self.publish_keys(moment)
    }

    fn withdraw_keys(&mut self, _: &[u8]) {}

    fn owner(&self, keys: &[u8]) -> Result<Identity, CryptoError> {
        let identity = keys.first_chunk().ok_or(CryptoError::Invalid)?;
        Ok(Identity(*identity))
    }

    fn start(&mut self, keys: &[u8], _: Moment<'_>) -> Result<Identity, CryptoError> {
        self.owner(keys)
    }

    fn seal(&mut self, _: Identity, event: &[u8], _: Moment<'_>) -> Result<Vec<u8>, CryptoError> {
        Ok([&self.0.0, event].concat())
    }

    fn sender(&self, sealed: &[u8]) -> Option<Identity> {
        self.owner(sealed).ok()
    }

    fn open(
        &mut self,
        from: Option<Identity>,
        sealed: &[u8],
        _: Moment<'_>,
    ) -> Result<(Identity, Vec<u8>), CryptoError> {
        let (sender, event) = sealed.split_at_checked(33).ok_or(CryptoError::Invalid)?;
        let sender = self.owner(sender)?;
        if from.is_some_and(|from| from != sender) {
            return Err(CryptoError::Invalid);
        }
        Ok((sender, event.to_vec()))
    }

    fn safety_code(&self, account: &PublicKey) -> Result<String, CryptoError> {
        let numbers = account.0.iter().map(|byte| format!("{byte:03}"));
        Ok(numbers.collect())
    }

    fn save(&self) -> Result<Vec<u8>, CryptoError> {
        Ok(self.0.0.to_vec())
    }

    fn restore(saved: &[u8]) -> Result<Self, CryptoError> {
        Self(Identity([0; 33])).owner(saved).map(Self)
    }

    fn save_session(&self, _: Identity) -> Result<Vec<u8>, CryptoError> {
        Ok(Vec::new())
    }

    fn restore_session(&mut self, _: Identity, _: &[u8]) -> Result<(), CryptoError> {
        Ok(())
    }

    fn forget(&mut self, _: Identity) {}
}
