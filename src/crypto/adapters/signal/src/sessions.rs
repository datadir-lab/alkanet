// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Sessions between two devices.

use crate::convert::{address, error, identity, key, run, time};
use crate::keys::Keys;
use crate::public_keys::{self, KeySet, REGISTRATION};
use crate::random::Source;
use crate::wrapping::{self, Message};
use alkanet_crypto_core::{CryptoError, Identity, Moment, Random, Sessions};
use libsignal_protocol::{
    Fingerprint, GenericSignedPreKey, IdentityKeyPair, InMemIdentityKeyStore, InMemSessionStore,
    KeyPair, KyberPreKeyRecord, PreKeyRecord, PreKeySignalMessage, SignalMessage,
    SignalProtocolError, SignedPreKeyRecord, Timestamp, kem, message_decrypt_prekey,
    message_decrypt_signal, message_encrypt, process_prekey_bundle,
};

/// Rounds that make it expensive to look for a key with a similar safety number. Signal uses the same.
const SAFETY_ROUNDS: u32 = 5200;

/// The identity and sessions of one device. They are lost when this is dropped.
pub struct SignalSessions {
    pair: IdentityKeyPair,
    me: Identity,
    key_sets: u32,
    identities: InMemIdentityKeyStore,
    sessions: InMemSessionStore,
    one_time: Keys<PreKeyRecord>,
    signed: Keys<SignedPreKeyRecord>,
    post_quantum: Keys<KyberPreKeyRecord>,
}

impl SignalSessions {
    /// Creates a new identity.
    ///
    /// # Panics
    /// Never, unless the library changes the length of its keys.
    #[must_use]
    pub fn new(random: &mut dyn Random) -> Self {
        let pair = IdentityKeyPair::generate(&mut Source(random));
        Self {
            pair,
            me: identity(pair.identity_key()).expect("keys have 33 bytes"),
            key_sets: 0,
            identities: InMemIdentityKeyStore::new(pair, REGISTRATION),
            sessions: InMemSessionStore::new(),
            one_time: Keys::default(),
            signed: Keys::default(),
            post_quantum: Keys::default(),
        }
    }

    /// How many published key sets nobody has used yet.
    #[must_use]
    pub fn unused_keys(&self) -> usize {
        let counts = [
            self.one_time.len(),
            self.signed.len(),
            self.post_quantum.len(),
        ];
        counts.into_iter().max().unwrap_or_default()
    }

    fn create_keys(
        &self,
        now: u64,
        random: &mut dyn Random,
    ) -> Result<KeySet, SignalProtocolError> {
        let number = self.key_sets + 1;
        let made = Timestamp::from_epoch_millis(now);
        let mut random = Source(random);
        let private = self.pair.private_key();
        let one_time = KeyPair::generate(&mut random);
        let signed = KeyPair::generate(&mut random);
        let signature = private.calculate_signature(&signed.public_key.serialize(), &mut random)?;
        let post_quantum = kem::KeyPair::generate(kem::KeyType::Kyber1024, &mut random);
        let public = post_quantum.public_key.serialize();
        let post_quantum_signature = private.calculate_signature(&public, &mut random)?;
        Ok(KeySet {
            number,
            one_time: PreKeyRecord::new(number.into(), &one_time),
            signed: SignedPreKeyRecord::new(number.into(), made, &signed, &signature),
            post_quantum: KyberPreKeyRecord::new(
                number.into(),
                made,
                &post_quantum,
                &post_quantum_signature,
            ),
        })
    }

    fn open_first(
        &mut self,
        from: Identity,
        message: &PreKeySignalMessage,
        random: &mut dyn Random,
    ) -> Result<Vec<u8>, SignalProtocolError> {
        let opened = run(message_decrypt_prekey(
            message,
            &address(from),
            &address(self.me),
            &mut self.sessions,
            &mut self.identities,
            &mut self.one_time,
            &self.signed,
            &mut self.post_quantum,
            &mut Source(random),
        ))?;
        // The session exists now. Without these keys, nobody can read its first messages later.
        self.signed.remove(message.signed_pre_key_id().into());
        Ok(opened.plaintext)
    }

    fn open_later(
        &mut self,
        from: Identity,
        message: &SignalMessage,
        random: &mut dyn Random,
    ) -> Result<Vec<u8>, SignalProtocolError> {
        run(message_decrypt_signal(
            message,
            &address(from),
            &address(self.me),
            &mut self.sessions,
            &mut self.identities,
            &mut Source(random),
        ))
    }
}

impl Sessions for SignalSessions {
    fn me(&self) -> Identity {
        self.me
    }

    fn publish_keys(&mut self, moment: Moment<'_>) -> Result<Vec<u8>, CryptoError> {
        let keys = self
            .create_keys(moment.now, moment.random)
            .map_err(|e| error(&e))?;
        let public = keys
            .encode(self.pair.identity_key())
            .map_err(|e| error(&e))?;
        self.key_sets = keys.number;
        self.one_time.insert(keys.number, keys.one_time);
        self.signed.insert(keys.number, keys.signed);
        self.post_quantum.insert(keys.number, keys.post_quantum);
        Ok(public)
    }

    fn owner(&self, keys: &[u8]) -> Result<Identity, CryptoError> {
        let bundle = public_keys::decode(keys)?;
        identity(bundle.identity_key().map_err(|e| error(&e))?)
    }

    fn start(&mut self, keys: &[u8], moment: Moment<'_>) -> Result<Identity, CryptoError> {
        let bundle = public_keys::decode(keys)?;
        let them = self.owner(keys)?;
        run(process_prekey_bundle(
            &address(them),
            &address(self.me),
            &mut self.sessions,
            &mut self.identities,
            &bundle,
            time(moment.now),
            &mut Source(moment.random),
        ))
        .map_err(|e| error(&e))?;
        Ok(them)
    }

    fn seal(
        &mut self,
        to: Identity,
        event: &[u8],
        moment: Moment<'_>,
    ) -> Result<Vec<u8>, CryptoError> {
        let recipient = key(to)?;
        let message = run(message_encrypt(
            event,
            &address(to),
            &address(self.me),
            &mut self.sessions,
            &mut self.identities,
            time(moment.now),
            &mut Source(moment.random),
        ))
        .map_err(|e| error(&e))?;
        wrapping::wrap(&recipient, &message)
    }

    fn open(
        &mut self,
        from: Option<Identity>,
        sealed: &[u8],
        moment: Moment<'_>,
    ) -> Result<(Identity, Vec<u8>), CryptoError> {
        let (sender, event) = match wrapping::unwrap(&self.pair, sealed)? {
            Message::First(message) => {
                let sender = identity(message.identity_key())?;
                if from.is_some_and(|expected| expected != sender) {
                    return Err(CryptoError::Invalid);
                }
                (sender, self.open_first(sender, &message, moment.random))
            }
            Message::Later(message) => {
                let sender = from.ok_or(CryptoError::NoSession)?;
                (sender, self.open_later(sender, &message, moment.random))
            }
        };
        event.map(|event| (sender, event)).map_err(|e| error(&e))
    }

    fn safety_number(&self, other: Identity) -> Result<String, CryptoError> {
        let (mine, theirs) = (self.pair.identity_key(), key(other)?);
        Fingerprint::new(2, SAFETY_ROUNDS, &self.me.0, mine, &other.0, &theirs)
            .and_then(|fingerprint| fingerprint.display_string())
            .map_err(|_| CryptoError::Invalid)
    }
}
