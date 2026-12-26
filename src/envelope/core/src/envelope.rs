// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What relays and routes see.

use crate::bytes::{FormatError, Reader, Writer};
use alloc::vec::Vec;
use core::fmt;

const VERSION: u8 = 1;

/// The largest encoded envelope, so that a relay can refuse more before reading it.
pub const MAX_ENVELOPE: usize = 80_000;

/// Where an envelope is dropped off. It is random and says nothing about its owner.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Address(pub [u8; 32]);

impl fmt::Debug for Address {
    /// Shows only the start, so that logs cannot be used to link messages.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Address({:02x}{:02x}..)", self.0[0], self.0[1])
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Envelope {
    pub to: Address,
    /// Milliseconds since 1970 after which relays delete it.
    pub expires_at: u64,
    /// The encrypted event.
    pub sealed: Vec<u8>,
}

impl Envelope {
    /// # Errors
    /// If the sealed message is too large.
    pub fn encode(&self) -> Result<Vec<u8>, FormatError> {
        let envelope = Writer::new()
            .byte(VERSION)
            .fixed(&self.to.0)
            .number(self.expires_at)
            .sized(&self.sealed)
            .finish();
        if envelope.len() > MAX_ENVELOPE {
            return Err(FormatError::TooLarge);
        }
        Ok(envelope)
    }

    /// # Errors
    /// If the bytes are not exactly one envelope.
    pub fn decode(bytes: &[u8]) -> Result<Self, FormatError> {
        if bytes.len() > MAX_ENVELOPE {
            return Err(FormatError::TooLarge);
        }
        let mut reader = Reader::new(bytes);
        reader.version(VERSION)?;
        let to = Address(reader.fixed()?);
        let expires_at = reader.number()?;
        let sealed = reader.sized()?.to_vec();
        reader.end()?;
        Ok(Self {
            to,
            expires_at,
            sealed,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Address, Envelope, MAX_ENVELOPE};
    use crate::FormatError;
    use alloc::{format, vec, vec::Vec};

    fn envelope(sealed: Vec<u8>) -> Envelope {
        Envelope {
            to: Address([0xAB; 32]),
            expires_at: 5,
            sealed,
        }
    }

    #[test]
    fn survives_a_round_trip() {
        let envelope = envelope(vec![9; 300]);
        assert_eq!(Envelope::decode(&envelope.encode().unwrap()), Ok(envelope));
    }

    #[test]
    fn rejects_changed_lengths_and_versions() {
        let good = envelope(vec![9; 3]).encode().unwrap();
        for end in 0..good.len() {
            assert_eq!(
                Envelope::decode(&good[..end]),
                Err(FormatError::WrongLength),
                "{end}"
            );
        }
        let longer = [good.as_slice(), &[0]].concat();
        assert_eq!(Envelope::decode(&longer), Err(FormatError::WrongLength));
        let newer = [&[2], &good[1..]].concat();
        assert_eq!(
            Envelope::decode(&newer),
            Err(FormatError::UnknownVersion(2))
        );
    }

    #[test]
    fn limits_the_size() {
        assert_eq!(
            envelope(vec![0; MAX_ENVELOPE]).encode(),
            Err(FormatError::TooLarge)
        );
        assert_eq!(
            Envelope::decode(&vec![1; MAX_ENVELOPE + 1]),
            Err(FormatError::TooLarge)
        );
    }

    #[test]
    fn logs_do_not_contain_addresses() {
        assert_eq!(format!("{:?}", Address([0xAB; 32])), "Address(abab..)");
    }
}
