// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The public keys that someone needs to start a session with us.

use alkanet_crypto_core::CryptoError;
use alkanet_envelope_core::{FormatError, Reader, Writer};
use libsignal_protocol::{
    DeviceId, GenericSignedPreKey, IdentityKey, KyberPreKeyRecord, PreKeyBundle, PreKeyRecord,
    PublicKey, SignalProtocolError, SignedPreKeyRecord, kem,
};

const VERSION: u8 = 1;
/// The library wants a number per installation. Ours have one identity each, so it is always the same.
pub const REGISTRATION: u32 = 1;

/// One set of one-time keys, all with the same number.
pub struct KeySet {
    pub number: u32,
    pub one_time: PreKeyRecord,
    pub signed: SignedPreKeyRecord,
    pub post_quantum: KyberPreKeyRecord,
}

impl KeySet {
    pub fn encode(&self, identity: &IdentityKey) -> Result<Vec<u8>, SignalProtocolError> {
        let keys = Writer::new()
            .byte(VERSION)
            .number(self.number.into())
            .sized(&identity.serialize())
            .sized(&self.one_time.public_key()?.serialize())
            .sized(&self.signed.public_key()?.serialize())
            .sized(&self.signed.signature()?)
            .sized(&self.post_quantum.public_key()?.serialize())
            .sized(&self.post_quantum.signature()?);
        Ok(keys.finish())
    }
}

struct Parts<'a> {
    number: u32,
    identity: &'a [u8],
    one_time: &'a [u8],
    signed: (&'a [u8], &'a [u8]),
    post_quantum: (&'a [u8], &'a [u8]),
}

fn split(bytes: &[u8]) -> Result<Parts<'_>, FormatError> {
    let mut reader = Reader::new(bytes);
    reader.version(VERSION)?;
    let parts = Parts {
        number: u32::try_from(reader.number()?).map_err(|_| FormatError::Invalid)?,
        identity: reader.sized()?,
        one_time: reader.sized()?,
        signed: (reader.sized()?, reader.sized()?),
        post_quantum: (reader.sized()?, reader.sized()?),
    };
    reader.end()?;
    Ok(parts)
}

fn bundle(parts: &Parts<'_>) -> Result<PreKeyBundle, SignalProtocolError> {
    let number = parts.number;
    PreKeyBundle::new(
        REGISTRATION,
        DeviceId::new(1).expect("1 is a valid device"),
        Some((number.into(), PublicKey::deserialize(parts.one_time)?)),
        number.into(),
        PublicKey::deserialize(parts.signed.0)?,
        parts.signed.1.to_vec(),
        number.into(),
        kem::PublicKey::deserialize(parts.post_quantum.0)?,
        parts.post_quantum.1.to_vec(),
        IdentityKey::decode(parts.identity)?,
    )
}

/// Reads keys from someone else. The library checks the signatures when a session starts.
pub fn decode(bytes: &[u8]) -> Result<PreKeyBundle, CryptoError> {
    let parts = split(bytes).map_err(|_| CryptoError::Invalid)?;
    bundle(&parts).map_err(|_| CryptoError::Invalid)
}
