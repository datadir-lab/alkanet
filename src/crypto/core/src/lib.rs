// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What the rest of the app needs from encryption. Adapters provide it.

#![no_std]

extern crate alloc;

mod calls;
mod hash;
mod phrase;
mod requests;
mod secret;
mod signatures;
mod vault;

pub use calls::{CALL_SECRET, FRAME_TAG, FrameOpener, FrameSealer, Side};
pub use hash::sha256;
pub use phrase::{PHRASE_SECRET, PhraseCheck, PhraseKey};
pub use requests::{AnswerKey, RelayKey, RequestSealer};
pub use secret::Secret;
pub use signatures::{AccountKey, IdentitySigner, PublicKey, Signer, Verifier};
pub use vault::{Drawer, Vault};

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

/// Random bytes, passed in so that simulations can be repeated.
pub trait Random {
    fn fill(&mut self, bytes: &mut [u8]);
}

/// The public identity key of a device.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Identity(pub [u8; 33]);

impl fmt::Debug for Identity {
    /// Shows only the start, so that logs do not identify people.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Identity({:02x}{:02x}..)", self.0[1], self.0[2])
    }
}

/// Time and randomness for one operation.
pub struct Moment<'a> {
    /// Milliseconds since 1970.
    pub now: u64,
    pub random: &'a mut dyn Random,
}

impl Moment<'_> {
    /// The same moment for one more operation.
    pub fn again(&mut self) -> Moment<'_> {
        Moment {
            now: self.now,
            random: &mut *self.random,
        }
    }

    /// New random bytes, for example for an address.
    #[must_use]
    pub fn bytes<const N: usize>(&mut self) -> [u8; N] {
        let mut bytes = [0; N];
        self.random.fill(&mut bytes);
        bytes
    }
}

/// Why something could not be encrypted or decrypted. It says nothing about keys or content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CryptoError {
    /// There is no session with this identity yet.
    NoSession,
    /// This message was opened before.
    Repeated,
    /// The message or keys are damaged, forged, or meant for someone else. Also a wrong passphrase.
    Invalid,
    /// A new passphrase is too short.
    ShortPassphrase,
}

/// A hash for chains of events (ADR-0072). Every adapter uses SHA-256, so that all devices agree on it.
pub trait Hasher {
    /// SHA-256 over `label` and then `bytes`.
    fn hash(&self, label: &[u8], bytes: &[u8]) -> [u8; 32];
}

/// Encrypted sessions between two devices.
///
/// Opening a message changes the session, so each message can be opened once. Implementations keep the
/// session unchanged when they return an error.
pub trait Sessions: IdentitySigner + Verifier + RequestSealer + Hasher + PhraseCheck {
    /// The keys that fit this [`Verifier`], made at random or from a recovery phrase.
    type Key: PhraseKey;

    /// Creates public keys with which one other person can start a session.
    ///
    /// # Errors
    /// If the keys cannot be created.
    fn publish_keys(&mut self, moment: Moment<'_>) -> Result<Vec<u8>, CryptoError>;

    /// Creates public keys with which any number of people can start a session, until they are withdrawn. Whoever
    /// copies this device before that can open the first message of each of them.
    ///
    /// # Errors
    /// If the keys cannot be created.
    fn publish_reusable_keys(&mut self, moment: Moment<'_>) -> Result<Vec<u8>, CryptoError>;

    /// Deletes the private part of public keys, so that nobody can use them any more.
    fn withdraw_keys(&mut self, keys: &[u8]);

    /// Whose public keys these are. They may still be forged until [`Sessions::start`] accepts them.
    ///
    /// # Errors
    /// If they are damaged.
    fn owner(&self, keys: &[u8]) -> Result<Identity, CryptoError>;

    /// Starts a session from someone's public keys, and returns who they are.
    ///
    /// # Errors
    /// If the keys are damaged or their signatures are wrong.
    fn start(&mut self, keys: &[u8], moment: Moment<'_>) -> Result<Identity, CryptoError>;

    /// # Errors
    /// If there is no session with `to`.
    fn seal(
        &mut self,
        to: Identity,
        event: &[u8],
        moment: Moment<'_>,
    ) -> Result<Vec<u8>, CryptoError>;

    /// Who seems to have written a message that can start a session, or `None` for any other message. It may
    /// be forged until [`Sessions::open`] accepts it, which can replace the session with this person.
    fn sender(&self, sealed: &[u8]) -> Option<Identity>;

    /// Opens a message. `from` is the sender we expect, or `None` if anyone may start a session here. A
    /// sender we expect has a session already, and cannot start a second one. With reusable keys, a message
    /// that starts a session counts once, also after [`Sessions::forget`].
    ///
    /// # Errors
    /// If the message is damaged, was opened before, or is from someone else.
    fn open(
        &mut self,
        from: Option<Identity>,
        sealed: &[u8],
        moment: Moment<'_>,
    ) -> Result<(Identity, Vec<u8>), CryptoError>;

    /// Digits that stand for one account. People read them to each other, to find out whether someone else is
    /// in between.
    ///
    /// # Errors
    /// If this is not an account.
    fn safety_code(&self, account: &PublicKey) -> Result<String, CryptoError>;

    /// The identity and the unused private keys, but no sessions. Only a [`Vault`] may keep them.
    ///
    /// # Errors
    /// If they cannot be written as bytes.
    fn save(&self) -> Result<Secret, CryptoError>;

    /// Reads what [`Sessions::save`] wrote.
    ///
    /// # Errors
    /// If it is damaged.
    fn restore(saved: &[u8]) -> Result<Self, CryptoError>
    where
        Self: Sized;

    /// The session with one person. Only a [`Vault`] may keep it.
    ///
    /// # Errors
    /// If there is no session with this person.
    fn save_session(&self, with: Identity) -> Result<Secret, CryptoError>;

    /// Reads what [`Sessions::save_session`] wrote.
    ///
    /// # Errors
    /// If it is damaged.
    fn restore_session(&mut self, with: Identity, saved: &[u8]) -> Result<(), CryptoError>;

    /// Deletes the session with one person.
    fn forget(&mut self, with: Identity);
}
