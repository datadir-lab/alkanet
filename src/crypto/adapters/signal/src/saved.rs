// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The private keys of a device as bytes.

use crate::keys::Keys;
use alkanet_crypto_core::CryptoError;
use alkanet_envelope_core::{FormatError, Reader, Writer};
use libsignal_protocol::{
    GenericSignedPreKey, IdentityKeyPair, KyberPreKeyRecord, PreKeyRecord, SignalProtocolError,
    SignedPreKeyRecord,
};

const VERSION: u8 = 1;

/// The identity, and private keys that nobody has used yet.
pub struct Saved {
    pub pair: IdentityKeyPair,
    /// How many key sets were made. Their numbers are never used again.
    pub key_sets: u32,
    pub one_time: Keys<PreKeyRecord>,
    pub signed: Keys<SignedPreKeyRecord>,
    pub post_quantum: Keys<KyberPreKeyRecord>,
}

impl Saved {
    pub fn encode(&self) -> Result<Vec<u8>, SignalProtocolError> {
        let start = Writer::new()
            .byte(VERSION)
            .sized(&self.pair.serialize())
            .number(self.key_sets.into());
        let writer = write(start, &self.one_time, PreKeyRecord::serialize)?;
        let writer = write(writer, &self.signed, SignedPreKeyRecord::serialize)?;
        let writer = write(writer, &self.post_quantum, KyberPreKeyRecord::serialize)?;
        Ok(writer.finish())
    }
}

pub fn decode(bytes: &[u8]) -> Result<Saved, CryptoError> {
    read_all(bytes).map_err(|_| CryptoError::Invalid)
}

fn read_all(bytes: &[u8]) -> Result<Saved, FormatError> {
    let mut reader = Reader::new(bytes);
    reader.version(VERSION)?;
    let pair = IdentityKeyPair::try_from(reader.sized()?);
    let saved = Saved {
        pair: pair.map_err(|_| FormatError::Invalid)?,
        key_sets: small(&mut reader)?,
        one_time: read(&mut reader, PreKeyRecord::deserialize)?,
        signed: read(&mut reader, SignedPreKeyRecord::deserialize)?,
        post_quantum: read(&mut reader, KyberPreKeyRecord::deserialize)?,
    };
    reader.end()?;
    Ok(saved)
}

fn write<T: Clone>(
    writer: Writer,
    keys: &Keys<T>,
    encode: impl Fn(&T) -> Result<Vec<u8>, SignalProtocolError>,
) -> Result<Writer, SignalProtocolError> {
    let mut writer = writer.number(keys.len() as u64);
    for (number, key) in keys.iter() {
        writer = writer.number((*number).into()).sized(&encode(key)?);
    }
    Ok(writer)
}

fn read<T: Clone>(
    reader: &mut Reader<'_>,
    decode: impl Fn(&[u8]) -> Result<T, SignalProtocolError>,
) -> Result<Keys<T>, FormatError> {
    let mut keys = Keys::default();
    for _ in 0..reader.number()? {
        let number = small(reader)?;
        let key = decode(reader.sized()?).map_err(|_| FormatError::Invalid)?;
        keys.insert(number, key);
    }
    Ok(keys)
}

fn small(reader: &mut Reader<'_>) -> Result<u32, FormatError> {
    u32::try_from(reader.number()?).map_err(|_| FormatError::Invalid)
}
