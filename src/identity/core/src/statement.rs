// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What the recovery key and the main device sign. See the spec about several devices.

use crate::device::Device;
use alkanet_crypto_core::{Identity, PublicKey, Random, Signer, Verifier};
use alkanet_envelope_core::{FormatError, Known, Reader, Writer};
use alloc::vec::Vec;

const VERSION: u8 = 1;
/// Different for each kind, so that a signature for one never counts for another.
const TERM: &[u8] = b"Alkanet account term 1";
const LIST: &[u8] = b"Alkanet device list 1";

/// How many devices an account may have.
pub const MAX_DEVICES: usize = 5;
/// How often a main device or phrase can be replaced.
pub const MAX_TERMS: usize = 100;

/// The keys that count from now on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    pub recovery: PublicKey,
    pub main: PublicKey,
}

/// Names the main device and the recovery key from now on. Signed by the recovery key before it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Term {
    /// Starts at 1 and rises by 1.
    pub number: u64,
    pub recovery: PublicKey,
    pub main: PublicKey,
    signature: Vec<u8>,
}

impl Term {
    /// `signer` is the recovery key that is valid until now. For the first term, it is the account itself.
    pub fn sign(
        account: &PublicKey,
        number: u64,
        named: Named,
        signer: &impl Signer,
        random: &mut dyn Random,
    ) -> Self {
        let mut term = Self {
            number,
            recovery: named.recovery,
            main: named.main,
            signature: Vec::new(),
        };
        term.signature = signer.sign(&term.statement(account), random);
        term
    }

    pub(crate) fn is_signed(
        &self,
        account: &PublicKey,
        by: &PublicKey,
        verifier: &impl Verifier,
    ) -> bool {
        verifier.is_signed(by, &self.statement(account), &self.signature)
    }

    /// Whether both say the same. Signatures may differ, because some methods use randomness.
    pub(crate) fn agrees(&self, other: &Self) -> bool {
        (self.number, &self.recovery, &self.main) == (other.number, &other.recovery, &other.main)
    }

    fn statement(&self, account: &PublicKey) -> Vec<u8> {
        let writer = Writer::new().sized(TERM).sized(&account.0);
        self.content(writer).finish()
    }

    fn content(&self, writer: Writer) -> Writer {
        writer
            .number(self.number)
            .sized(&self.recovery.0)
            .sized(&self.main.0)
    }

    fn write(&self, writer: Writer) -> Writer {
        self.content(writer).sized(&self.signature)
    }

    fn read(reader: &mut Reader<'_>) -> Result<Self, FormatError> {
        Ok(Self {
            number: reader.number()?,
            recovery: PublicKey(reader.sized()?.to_vec()),
            main: PublicKey(reader.sized()?.to_vec()),
            signature: reader.sized()?.to_vec(),
        })
    }
}

/// Which list this is, and when it was signed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Issue {
    /// The term in which the signer is the main device.
    pub term: u64,
    /// Rises with every list of the term.
    pub number: u64,
    /// Milliseconds since 1970, according to the main device.
    pub at: u64,
}

/// All devices of an account. Signed by the main device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceList {
    pub issue: Issue,
    pub devices: Vec<Device>,
    signature: Vec<u8>,
}

impl DeviceList {
    pub fn sign(
        account: &PublicKey,
        issue: Issue,
        devices: Vec<Device>,
        main: &impl Signer,
        random: &mut dyn Random,
    ) -> Self {
        let mut list = Self {
            issue,
            devices,
            signature: Vec::new(),
        };
        list.signature = main.sign(&list.statement(account), random);
        list
    }

    pub(crate) fn is_signed(
        &self,
        account: &PublicKey,
        by: &PublicKey,
        verifier: &impl Verifier,
    ) -> bool {
        verifier.is_signed(by, &self.statement(account), &self.signature)
    }

    /// Whether both name the same devices at the same time.
    pub(crate) fn agrees(&self, other: &Self) -> bool {
        self.issue == other.issue
            && self.devices.len() == other.devices.len()
            && self.devices.iter().zip(&other.devices).all(Device::same)
    }

    pub(crate) fn has(&self, identity: Identity) -> bool {
        let mut devices = self.devices.iter();
        devices.any(|device| device.identity == identity)
    }

    fn statement(&self, account: &PublicKey) -> Vec<u8> {
        let writer = Writer::new().sized(LIST).sized(&account.0);
        self.content(writer).finish()
    }

    fn content(&self, writer: Writer) -> Writer {
        let start = writer
            .number(self.issue.term)
            .number(self.issue.number)
            .number(self.issue.at)
            .number(self.devices.len() as u64);
        let devices = self.devices.iter();
        devices.fold(start, |writer, device| device.write(writer))
    }

    fn read(reader: &mut Reader<'_>) -> Result<Self, FormatError> {
        let issue = Issue {
            term: reader.number()?,
            number: reader.number()?,
            at: reader.number()?,
        };
        Ok(Self {
            issue,
            devices: several(reader, MAX_DEVICES, Device::read)?,
            signature: reader.sized()?.to_vec(),
        })
    }
}

/// Everything that someone needs to check who belongs to an account.
///
/// A contact who knows the first terms may be sent only the ones after them: a partial proof, whose first term
/// number is above 1. Only [`crate::Account::learn`] accepts it, and only from the term that follows the last
/// one it knows. See ADR-0075.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proof {
    /// All terms from the first one, or from the one after a term that the reader knows.
    pub terms: Vec<Term>,
    pub list: DeviceList,
}

impl Proof {
    /// The account that this is about: the recovery key that the first term names. It is not proved yet.
    /// `None` for a partial proof, which does not start at the first term.
    #[must_use]
    pub fn account(&self) -> Option<&PublicKey> {
        let first = self.terms.first().filter(|term| term.number == 1);
        first.map(|term| &term.recovery)
    }

    /// The same proof with only the terms after term `known`, for a contact who knows the terms up to it. The list
    /// stays. After 0, it is the whole proof.
    #[must_use]
    pub fn since(&self, known: u64) -> Self {
        let after = self.terms.iter().filter(|term| term.number > known);
        Self {
            terms: after.cloned().collect(),
            list: self.list.clone(),
        }
    }

    /// Which list this is, as events name it.
    #[must_use]
    pub const fn known(&self) -> Known {
        Known {
            term: self.list.issue.term,
            number: self.list.issue.number,
        }
    }

    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let start = Writer::new().byte(VERSION).number(self.terms.len() as u64);
        let terms = self.terms.iter();
        let writer = terms.fold(start, |writer, term| term.write(writer));
        let writer = self.list.content(writer);
        writer.sized(&self.list.signature).finish()
    }

    /// Reads a proof. It still has to be checked, see [`crate::Account::learn`].
    ///
    /// # Errors
    /// If the bytes are not exactly one proof.
    pub fn decode(bytes: &[u8]) -> Result<Self, FormatError> {
        let mut reader = Reader::new(bytes);
        reader.version(VERSION)?;
        let proof = Self {
            terms: several(&mut reader, MAX_TERMS, Term::read)?,
            list: DeviceList::read(&mut reader)?,
        };
        reader.end()?;
        Ok(proof)
    }
}

fn several<T>(
    reader: &mut Reader<'_>,
    most: usize,
    read: impl Fn(&mut Reader<'_>) -> Result<T, FormatError>,
) -> Result<Vec<T>, FormatError> {
    let count = usize::try_from(reader.number()?).map_err(|_| FormatError::TooLarge)?;
    if count > most {
        return Err(FormatError::TooLarge);
    }
    (0..count).map(|_| read(reader)).collect()
}
