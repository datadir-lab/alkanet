// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Numbered events, so that a copied device is noticed (ADR-0072). Each author device numbers its events to each
//! reader account, and names the hash of the one before.

use crate::bytes::{FormatError, Reader, Writer};
use crate::padding;

/// Written before the event's unpadded bytes when they are hashed, so that the hash means nothing else.
pub const LABEL: &[u8] = b"alkanet event chain 1";

/// The previous hash of the first event in a chain.
pub const FIRST: [u8; 32] = [0; 32];

/// Where an event stands in the chain of its author device to one reader account.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chain {
    /// Starts at 1, and rises by 1 with each event in the chain.
    pub number: u64,
    /// The hash of the author's event before this one in the same chain, or [`FIRST`].
    pub previous: [u8; 32],
}

impl Chain {
    pub(crate) fn write(self, writer: Writer) -> Writer {
        writer.number(self.number).fixed(&self.previous)
    }

    pub(crate) fn read(reader: &mut Reader<'_>) -> Result<Self, FormatError> {
        Ok(Self {
            number: reader.number()?,
            previous: reader.fixed()?,
        })
    }
}

/// The bytes of a padded event that its hash covers: the event without its padding.
///
/// # Errors
/// If the bytes are not padded as events are.
pub fn unpadded(padded: &[u8]) -> Result<&[u8], FormatError> {
    padding::unpad(padded)
}
