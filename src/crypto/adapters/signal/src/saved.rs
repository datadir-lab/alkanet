// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The private keys of a device as bytes.

use crate::keys::{Keys, Stores};
use crate::reusable::Reusable;
use alkanet_crypto_core::CryptoError;
use alkanet_envelope_core::{FormatError, Reader, Writer};
use libsignal_protocol::{
    GenericSignedPreKey, IdentityKeyPair, KyberPreKeyRecord, PreKeyRecord, SignalProtocolError,
    SignedPreKeyRecord,
};

const VERSION: u8 = 1;

/// The identity, private keys that nobody has used yet, and those that can be used again.
pub struct Saved {
    pub pair: IdentityKeyPair,
    pub single: Stores,
    pub reusable: Reusable,
}

impl Saved {
    pub fn encode(&self) -> Result<Vec<u8>, SignalProtocolError> {
        let start = Writer::new()
            .byte(VERSION)
            .sized(&self.pair.serialize())
            .number(0);
        let writer = write(start, &self.single.one_time, PreKeyRecord::serialize)?;
        let writer = write(writer, &self.single.signed, SignedPreKeyRecord::serialize)?;
        let writer = write(
            writer,
            &self.single.post_quantum,
            KyberPreKeyRecord::serialize,
        )?;
        // Accounts without a public address are written as before there were any.
        let writer = if self.reusable.is_empty() {
            writer
        } else {
            self.reusable.write(writer)?
        };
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
    // This was the number of key sets. Every invite told it, so they have random numbers now.
    small(&mut reader)?;
    let mut saved = Saved {
        pair: pair.map_err(|_| FormatError::Invalid)?,
        single: Stores {
            one_time: read(&mut reader, PreKeyRecord::deserialize)?,
            signed: read(&mut reader, SignedPreKeyRecord::deserialize)?,
            post_quantum: read(&mut reader, KyberPreKeyRecord::deserialize)?,
        },
        reusable: Reusable::default(),
    };
    if !reader.is_empty() {
        saved.reusable = Reusable::read(&mut reader)?;
    }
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

pub fn small(reader: &mut Reader<'_>) -> Result<u32, FormatError> {
    u32::try_from(reader.number()?).map_err(|_| FormatError::Invalid)
}
