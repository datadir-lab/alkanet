// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Sessions between two devices.

use crate::convert::{address, error, identity, key, run, time};
use crate::keys::Keys;
use crate::public_keys::{self, KeySet, REGISTRATION};
use crate::random::Source;
use crate::saved::{self, Saved};
use crate::signatures::{Signatures, SigningKey, identity_message};
use crate::store::Store;
use crate::wrapping::{self, Message};
use alkanet_crypto_core::{
    CryptoError, Identity, IdentitySigner, Moment, PublicKey, Random, Sessions, Verifier,
};
use libsignal_protocol::{
    Fingerprint, IdentityKey, IdentityKeyPair, InMemIdentityKeyStore, PreKeySignalMessage,
    PublicKey as CurveKey, SessionRecord, SignalMessage, SignalProtocolError,
    message_decrypt_prekey, message_decrypt_signal, message_encrypt, process_prekey_bundle,
};

/// Rounds that make it expensive to look for a key with a similar safety number. Signal uses the same.
const SAFETY_ROUNDS: u32 = 5200;

/// The identity and sessions of one device. They are lost when this is dropped, unless saved.
pub struct SignalSessions {
    me: Identity,
    identities: InMemIdentityKeyStore,
    sessions: Store,
    own: Saved,
}

impl SignalSessions {
    /// Creates a new identity.
    ///
    /// # Panics
    /// Never, unless the library changes the length of its keys.
    #[must_use]
    pub fn new(random: &mut dyn Random) -> Self {
        let saved = Saved {
            pair: IdentityKeyPair::generate(&mut Source(random)),
            one_time: Keys::default(),
            signed: Keys::default(),
            post_quantum: Keys::default(),
        };
        Self::with(saved).expect("keys have 33 bytes")
    }

    fn with(saved: Saved) -> Result<Self, CryptoError> {
        Ok(Self {
            me: identity(saved.pair.identity_key())?,
            identities: InMemIdentityKeyStore::new(saved.pair, REGISTRATION),
            sessions: Store::default(),
            own: saved,
        })
    }

    /// How many published key sets nobody has used yet.
    #[must_use]
    pub fn unused_keys(&self) -> usize {
        let counts = [
            self.own.one_time.len(),
            self.own.signed.len(),
            self.own.post_quantum.len(),
        ];
        counts.into_iter().max().unwrap_or_default()
    }

    /// Not a count, because everyone with an invite could read from it how many there are.
    fn unused_number(&self, random: &mut dyn Random) -> u32 {
        loop {
            let mut number = [0; 4];
            random.fill(&mut number);
            let number = u32::from_be_bytes(number);
            let own = &self.own;
            let used = own.one_time.contains(number)
                || own.signed.contains(number)
                || own.post_quantum.contains(number);
            if number != 0 && !used {
                return number;
            }
        }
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
            &mut self.own.one_time,
            &self.own.signed,
            &mut self.own.post_quantum,
            &mut Source(random),
        ))?;
        // The session exists now. Without these keys, nobody can read its first messages later.
        self.own.signed.remove(message.signed_pre_key_id().into());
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

impl IdentitySigner for SignalSessions {
    fn identity(&self) -> Identity {
        self.me
    }

    /// # Panics
    /// Never, unless the library changes.
    fn sign_as_identity(&self, statement: &[u8], random: &mut dyn Random) -> Vec<u8> {
        let private = self.own.pair.private_key();
        let signature =
            private.calculate_signature(&identity_message(statement), &mut Source(random));
        signature.expect("signing cannot fail").into_vec()
    }
}

impl Verifier for SignalSessions {
    fn is_signed(&self, by: &PublicKey, statement: &[u8], signature: &[u8]) -> bool {
        Signatures.is_signed(by, statement, signature)
    }

    fn is_signed_by_identity(&self, by: Identity, statement: &[u8], signature: &[u8]) -> bool {
        Signatures.is_signed_by_identity(by, statement, signature)
    }
}

impl Sessions for SignalSessions {
    type Key = SigningKey;

    fn publish_keys(&mut self, mut moment: Moment<'_>) -> Result<Vec<u8>, CryptoError> {
        let number = self.unused_number(moment.again().random);
        let keys = KeySet::create(number, &self.own.pair, &mut moment);
        let keys = keys.map_err(|e| error(&e))?;
        let public = keys
            .encode(self.own.pair.identity_key())
            .map_err(|e| error(&e))?;
        self.own.one_time.insert(keys.number, keys.one_time);
        self.own.signed.insert(keys.number, keys.signed);
        self.own.post_quantum.insert(keys.number, keys.post_quantum);
        Ok(public)
    }

    fn withdraw_keys(&mut self, keys: &[u8]) {
        if let Some(number) = public_keys::number(keys) {
            self.own.one_time.remove(number);
            self.own.signed.remove(number);
            self.own.post_quantum.remove(number);
        }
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

    fn sender(&self, sealed: &[u8]) -> Option<Identity> {
        match wrapping::unwrap(&self.own.pair, sealed).ok()? {
            Message::First(message) => identity(message.identity_key()).ok(),
            Message::Later(_) => None,
        }
    }

    fn open(
        &mut self,
        from: Option<Identity>,
        sealed: &[u8],
        moment: Moment<'_>,
    ) -> Result<(Identity, Vec<u8>), CryptoError> {
        let (sender, event) = match wrapping::unwrap(&self.own.pair, sealed)? {
            Message::First(message) => {
                let sender = identity(message.identity_key())?;
                // We delete these keys when a session starts. Until we answer, its first message is repeated.
                let number = message.signed_pre_key_id().into();
                let is_new = self.own.signed.contains(number);
                if from.is_some_and(|expected| expected != sender || is_new) {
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

    /// The library makes half of the digits from each side, so with the same account twice, one half is its
    /// code. An account has a hash instead of a key, which has the same length and is only hashed again here.
    fn safety_code(&self, account: &PublicKey) -> Result<String, CryptoError> {
        let key = CurveKey::from_djb_public_key_bytes(&account.0);
        let key = key
            .map(IdentityKey::new)
            .map_err(|_| CryptoError::Invalid)?;
        let name = &account.0;
        let mut digits = Fingerprint::new(2, SAFETY_ROUNDS, name, &key, name, &key)
            .and_then(|fingerprint| fingerprint.display_string())
            .map_err(|_| CryptoError::Invalid)?;
        digits.truncate(digits.len() / 2);
        Ok(digits)
    }

    fn save(&self) -> Result<Vec<u8>, CryptoError> {
        self.own.encode().map_err(|e| error(&e))
    }

    fn restore(saved: &[u8]) -> Result<Self, CryptoError> {
        Self::with(saved::decode(saved)?)
    }

    fn save_session(&self, with: Identity) -> Result<Vec<u8>, CryptoError> {
        let session = self.sessions.get(&address(with));
        let session = session.ok_or(CryptoError::NoSession)?;
        session.serialize().map_err(|e| error(&e))
    }

    fn restore_session(&mut self, with: Identity, saved: &[u8]) -> Result<(), CryptoError> {
        let session = SessionRecord::deserialize(saved).map_err(|e| error(&e))?;
        self.sessions.insert(address(with), session);
        Ok(())
    }

    fn forget(&mut self, with: Identity) {
        self.sessions.remove(&address(with));
    }
}
