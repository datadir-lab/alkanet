// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A device, and its own agreement to belong to an account.

use alkanet_crypto_core::{Identity, IdentitySigner, PublicKey, Random, Signer, Verifier};
use alkanet_envelope_core::{FormatError, Reader, Writer};
use alloc::vec::Vec;

const JOIN: &[u8] = b"Alkanet device joins account 1";

/// One device in a list. Without its own two signatures, it does not count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    /// Whom sessions with this device are with.
    pub identity: Identity,
    /// Signs lists, if this is the main device.
    pub key: PublicKey,
    signature: Vec<u8>,
    identity_signature: Vec<u8>,
}

impl Device {
    /// The device agrees to belong to `account`. It holds the keys of its sessions, and one for lists.
    pub fn join(
        account: &PublicKey,
        sessions: &impl IdentitySigner,
        own: &impl Signer,
        random: &mut dyn Random,
    ) -> Self {
        let (identity, key) = (sessions.identity(), own.public());
        let statement = statement(account, identity, &key);
        Self {
            identity,
            key,
            signature: own.sign(&statement, random),
            identity_signature: sessions.sign_as_identity(&statement, random),
        }
    }

    pub(crate) fn agreed(&self, account: &PublicKey, verifier: &impl Verifier) -> bool {
        let Self { identity, key, .. } = self;
        let statement = statement(account, *identity, key);
        verifier.is_signed(key, &statement, &self.signature)
            && verifier.is_signed_by_identity(*identity, &statement, &self.identity_signature)
    }

    /// Whether both are the same device. Signatures may differ, because some methods use randomness.
    pub(crate) fn same((one, other): (&Self, &Self)) -> bool {
        (one.identity, &one.key) == (other.identity, &other.key)
    }

    pub(crate) fn write(&self, writer: Writer) -> Writer {
        writer
            .fixed(&self.identity.0)
            .sized(&self.key.0)
            .sized(&self.signature)
            .sized(&self.identity_signature)
    }

    pub(crate) fn read(reader: &mut Reader<'_>) -> Result<Self, FormatError> {
        Ok(Self {
            identity: Identity(reader.fixed()?),
            key: PublicKey(reader.sized()?.to_vec()),
            signature: reader.sized()?.to_vec(),
            identity_signature: reader.sized()?.to_vec(),
        })
    }
}

fn statement(account: &PublicKey, identity: Identity, key: &PublicKey) -> Vec<u8> {
    let writer = Writer::new().sized(JOIN).sized(&account.0);
    writer.fixed(&identity.0).sized(&key.0).finish()
}
