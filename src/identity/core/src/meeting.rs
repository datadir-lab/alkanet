// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! How two accounts meet. Each shows who it is, and signs the keys with which the chat started. Otherwise
//! someone in between could pass on both accounts unchanged. See ADR-0025.

use crate::account::{Account, Refused};
use crate::statement::Proof;
use alkanet_crypto_core::{Identity, PublicKey, Random, Signer, Verifier};
use alkanet_envelope_core::{FormatError, Reader, Writer};
use alloc::vec::Vec;

const VERSION: u8 = 1;
const MEETING: &[u8] = b"Alkanet meeting 1";

/// What we know about a chat before the other person has shown their account.
#[derive(Clone, Copy, Debug)]
pub struct Meeting<'a> {
    /// Our own account.
    pub me: &'a PublicKey,
    /// The public keys from the invite.
    pub keys: &'a [u8],
    /// The device on the other side of the session.
    pub with: Identity,
    /// The account that the invite named, if they invited us.
    pub expected: Option<&'a PublicKey>,
}

/// An account, shown to one person at the start of one chat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Introduction {
    pub proof: Proof,
    signature: Vec<u8>,
}

impl Introduction {
    /// `device` is the key of the device that writes. `keys` are those from the invite.
    ///
    /// # Panics
    /// If our own proof has no terms.
    pub fn sign(
        proof: Proof,
        to: &PublicKey,
        keys: &[u8],
        device: &impl Signer,
        random: &mut dyn Random,
    ) -> Self {
        let me = proof.account().expect("our own proof has a first term");
        let signature = device.sign(&statement(me, to, keys), random);
        Self { proof, signature }
    }

    /// Checks who is on the other side.
    ///
    /// # Errors
    /// If it is another account than expected, another device, or a chat that started with other keys.
    pub fn check(
        self,
        meeting: &Meeting<'_>,
        now: u64,
        verifier: &impl Verifier,
    ) -> Result<Account, Refused> {
        let id = self.proof.account().ok_or(Refused::Invalid)?.clone();
        let expected = meeting.expected.is_none_or(|expected| *expected == id);
        if !expected || id == *meeting.me {
            return Err(Refused::Invalid);
        }
        let account = Account::meet(id, self.proof, now, verifier)?;
        let key = account.key_of(meeting.with).ok_or(Refused::Invalid)?;
        let statement = statement(account.id(), meeting.me, meeting.keys);
        if !verifier.is_signed(key, &statement, &self.signature) {
            return Err(Refused::Invalid);
        }
        Ok(account)
    }

    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let writer = Writer::new().byte(VERSION).sized(&self.proof.encode());
        writer.sized(&self.signature).finish()
    }

    /// Reads an introduction. It still has to be checked.
    ///
    /// # Errors
    /// If the bytes are not exactly one introduction.
    pub fn decode(bytes: &[u8]) -> Result<Self, FormatError> {
        let mut reader = Reader::new(bytes);
        reader.version(VERSION)?;
        let introduction = Self {
            proof: Proof::decode(reader.sized()?)?,
            signature: reader.sized()?.to_vec(),
        };
        reader.end()?;
        Ok(introduction)
    }
}

fn statement(from: &PublicKey, to: &PublicKey, keys: &[u8]) -> Vec<u8> {
    let writer = Writer::new().sized(MEETING).sized(&from.0).sized(&to.0);
    writer.sized(keys).finish()
}
