// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Sessions without encryption, for testing the rules around them. Anyone can pretend to be any device, as
//! if Curve25519 was broken. Only account keys cannot be pretended.
//!
//! Like Signal's sessions, each sealed message uses its own message key: a number per session, at the end. A
//! second message with a key that was opened before is `Repeated`, whatever it holds. Whoever copies a device
//! copies the numbers too.

use alkanet_crypto_core::{
    AccountKey, AnswerKey, CryptoError, Hasher, Identity, IdentitySigner, Moment, PublicKey,
    Random, RelayKey, RequestSealer, Secret, Sessions, Signer, Verifier,
};
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hash, Hasher as _};

/// The bytes of a message key.
const KEY: usize = 8;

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

/// How long a signature of an account key is with both methods (ADR-0024).
const SIGNATURE: usize = 5_357;

thread_local! {
    static REAL_SIZES: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// From now on in this test, account keys sign as long as real ones, so that accounts are as large as real ones.
#[allow(
    dead_code,
    reason = "only some test programs need accounts of real size"
)]
pub fn real_sizes() {
    REAL_SIZES.with(|real| real.set(true));
}

/// What an account key signs: the key and the statement. With real sizes, the key and a hash of the statement,
/// filled up to exactly the length of a real signature, so that a signature of a long list is not longer than
/// a real one.
fn signature(by: &[u8], statement: &[u8]) -> Vec<u8> {
    if !REAL_SIZES.with(std::cell::Cell::get) {
        return [by, statement].concat();
    }
    let mut hasher = DefaultHasher::new();
    statement.hash(&mut hasher);
    let mut signature = [by, &hasher.finish().to_be_bytes()].concat();
    signature.resize(SIGNATURE, 0);
    signature
}

/// An account key whose signature repeats the statement.
pub struct Key([u8; 8]);

impl Signer for Key {
    fn public(&self) -> PublicKey {
        PublicKey(self.0.to_vec())
    }

    fn sign(&self, statement: &[u8], _: &mut dyn Random) -> Vec<u8> {
        signature(&self.0, statement)
    }
}

impl AccountKey for Key {
    fn create(random: &mut dyn Random) -> Self {
        let mut bytes = [0; 8];
        random.fill(&mut bytes);
        Self(bytes)
    }

    fn save(&self) -> Secret {
        Secret::copy_from(&self.0)
    }

    fn restore(saved: &[u8]) -> Result<Self, CryptoError> {
        saved.try_into().map(Self).map_err(|_| CryptoError::Invalid)
    }
}

/// Puts the sender in front of the event instead of encrypting it, and the message key after it.
pub struct Plain {
    pub me: Identity,
    /// The last message key used for each device.
    sent: BTreeMap<Identity, u64>,
    /// The message keys opened from each device.
    opened: BTreeMap<Identity, BTreeSet<u64>>,
}

impl Plain {
    pub const fn new(me: Identity) -> Self {
        Self {
            me,
            sent: BTreeMap::new(),
            opened: BTreeMap::new(),
        }
    }
}

/// An event is padded to a multiple of 256 bytes, so whatever is left over is the message key.
fn split(rest: &[u8]) -> (&[u8], Option<u64>) {
    match rest.len() % 256 {
        KEY => {
            let (event, key) = rest.split_at(rest.len() - KEY);
            (
                event,
                Some(u64::from_be_bytes(key.try_into().expect("8 bytes"))),
            )
        }
        _ => (rest, None),
    }
}

impl IdentitySigner for Plain {
    fn identity(&self) -> Identity {
        self.me
    }

    fn sign_as_identity(&self, statement: &[u8], _: &mut dyn Random) -> Vec<u8> {
        [&self.me.0, statement].concat()
    }
}

/// Not SHA-256, but just as deterministic, which is all that tests need.
impl Hasher for Plain {
    fn hash(&self, label: &[u8], bytes: &[u8]) -> [u8; 32] {
        let mut hash = [0; 32];
        for (lane, part) in hash.chunks_mut(8).enumerate() {
            let mut hasher = DefaultHasher::new();
            (lane, label, bytes).hash(&mut hasher);
            part.copy_from_slice(&hasher.finish().to_be_bytes());
        }
        hash
    }
}

impl Verifier for Plain {
    fn is_signed(&self, by: &PublicKey, statement: &[u8], signed: &[u8]) -> bool {
        signed == signature(&by.0, statement)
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
        let key = AnswerKey::random(random);
        Ok(([key.expose().as_slice(), request].concat(), key))
    }

    fn open_answer(&self, key: &AnswerKey, sealed: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let answer = sealed.strip_prefix(key.expose());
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

impl Sessions for Plain {
    type Key = Key;

    /// The identity, and something that differs for each invite.
    fn publish_keys(&mut self, moment: Moment<'_>) -> Result<Vec<u8>, CryptoError> {
        let mut fresh = [0; 8];
        moment.random.fill(&mut fresh);
        Ok([&self.me.0[..], &fresh].concat())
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

    fn seal(&mut self, to: Identity, event: &[u8], _: Moment<'_>) -> Result<Vec<u8>, CryptoError> {
        let key = self.sent.entry(to).or_default();
        *key += 1;
        Ok([&self.me.0, event, &key.to_be_bytes()].concat())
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
        let (sender, rest) = sealed.split_at_checked(33).ok_or(CryptoError::Invalid)?;
        let sender = self.owner(sender)?;
        if from.is_some_and(|from| from != sender) {
            return Err(CryptoError::Invalid);
        }
        let (event, key) = split(rest);
        if let Some(key) = key
            && !self.opened.entry(sender).or_default().insert(key)
        {
            return Err(CryptoError::Repeated);
        }
        Ok((sender, event.to_vec()))
    }

    fn safety_code(&self, account: &PublicKey) -> Result<String, CryptoError> {
        let numbers = account.0.iter().map(|byte| format!("{byte:03}"));
        Ok(numbers.collect())
    }

    fn save(&self) -> Result<Secret, CryptoError> {
        Ok(Secret::copy_from(&self.me.0))
    }

    fn restore(saved: &[u8]) -> Result<Self, CryptoError> {
        Self::new(Identity([0; 33])).owner(saved).map(Self::new)
    }

    /// The last key sent, and the keys opened.
    fn save_session(&self, with: Identity) -> Result<Secret, CryptoError> {
        let sent = self.sent.get(&with).copied().unwrap_or_default();
        let opened = self.opened.get(&with).into_iter().flatten();
        Ok(Secret::new(
            [sent]
                .into_iter()
                .chain(opened.copied())
                .flat_map(u64::to_be_bytes)
                .collect(),
        ))
    }

    fn restore_session(&mut self, with: Identity, saved: &[u8]) -> Result<(), CryptoError> {
        let mut numbers = saved
            .as_chunks::<KEY>()
            .0
            .iter()
            .map(|key| u64::from_be_bytes(*key));
        let Some(sent) = numbers.next() else {
            return Ok(());
        };
        self.sent.insert(with, sent);
        self.opened.insert(with, numbers.collect());
        Ok(())
    }

    /// A new session with the same device has new message keys, as in Signal: the keys sent go on rising.
    fn forget(&mut self, with: Identity) {
        self.opened.remove(&with);
    }
}

/// The event in a sealed message: without the sender in front and the message key at the end, which a message that
/// a test wrote by hand may not have.
#[allow(dead_code, reason = "only the meeting tests read events")]
pub fn event_bytes(sealed: &[u8]) -> &[u8] {
    split(&sealed[33..]).0
}
