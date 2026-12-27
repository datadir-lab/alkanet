// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What someone with a public address shows at their relay. See ADR-0038.

use crate::account::{Account, Refused};
use crate::public::PublicAddress;
use crate::statement::Proof;
use alkanet_crypto_core::{Identity, PublicKey, Random, Signer, Verifier};
use alkanet_envelope_core::{Address, FormatError, Reader, Writer};
use alloc::vec::Vec;

const VERSION: u8 = 1;
const CARD: &[u8] = b"Alkanet public card 1";

/// How long a card counts, in milliseconds. A relay could otherwise show an old one forever.
pub const CARD_COUNTS_FOR: u64 = 14 * 24 * 3_600_000;

/// The keys with which strangers can write to an account, signed by it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub proof: Proof,
    pub shown: Shown,
    signature: Vec<u8>,
}

/// What a card says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    /// The mailbox where it belongs. A replaced address must not get the card of the new one.
    pub address: Address,
    /// Milliseconds since 1970, according to its owner.
    pub at: u64,
    /// Public keys that many people can use.
    pub keys: Vec<u8>,
}

impl Card {
    /// `device` is the key of the device that owns the keys.
    ///
    /// # Panics
    /// If our own proof has no terms.
    pub fn sign(proof: Proof, shown: Shown, device: &impl Signer, random: &mut dyn Random) -> Self {
        let me = proof.account().expect("our own proof has a first term");
        let signature = device.sign(&shown.statement(me), random);
        Self {
            proof,
            shown,
            signature,
        }
    }

    /// Returns the keys, if whoever has this address put them there. `owner` is the device that they belong to.
    ///
    /// # Errors
    /// If it is the card of someone else, of another address, or too old.
    pub fn check(
        self,
        public: &PublicAddress,
        owner: Identity,
        now: u64,
        verifier: &impl Verifier,
    ) -> Result<Vec<u8>, Refused> {
        let id = &public.account;
        let account = Account::meet(id.clone(), self.proof, now, verifier)?;
        let key = account.key_of(owner).ok_or(Refused::Invalid)?;
        let statement = self.shown.statement(id);
        if self.shown.address != public.address
            || !verifier.is_signed(key, &statement, &self.signature)
        {
            return Err(Refused::Invalid);
        }
        if self.shown.at.saturating_add(CARD_COUNTS_FOR) <= now {
            return Err(Refused::Old);
        }
        Ok(self.shown.keys)
    }

    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let writer = Writer::new().byte(VERSION).sized(&self.proof.encode());
        let writer = self.shown.write(writer);
        writer.sized(&self.signature).finish()
    }

    /// Reads a card. It still has to be checked.
    ///
    /// # Errors
    /// If the bytes are not exactly one card.
    pub fn decode(bytes: &[u8]) -> Result<Self, FormatError> {
        let mut reader = Reader::new(bytes);
        reader.version(VERSION)?;
        let card = Self {
            proof: Proof::decode(reader.sized()?)?,
            shown: Shown {
                address: Address(reader.fixed()?),
                at: reader.number()?,
                keys: reader.sized()?.to_vec(),
            },
            signature: reader.sized()?.to_vec(),
        };
        reader.end()?;
        Ok(card)
    }
}

impl Shown {
    fn write(&self, writer: Writer) -> Writer {
        let writer = writer.fixed(&self.address.0).number(self.at);
        writer.sized(&self.keys)
    }

    fn statement(&self, account: &PublicKey) -> Vec<u8> {
        let writer = Writer::new().sized(CARD).sized(&account.0);
        self.write(writer).finish()
    }
}
