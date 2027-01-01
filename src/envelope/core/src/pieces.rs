// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Pieces of pictures and recordings.

use crate::bytes::{FormatError, Reader};
use crate::event::{Body, EventId, MAX_PARTS, MAX_PIECE, Media};

pub fn read_piece(
    media: Media,
    reader: &mut Reader<'_>,
    length: usize,
) -> Result<Body, FormatError> {
    let of = EventId(reader.fixed()?);
    let (part, parts) = (reader.byte()?, reader.byte()?);
    let bytes = reader.take(length - 18)?.to_vec();
    check_piece(part, parts, &bytes)?;
    Ok(Body::Piece {
        media,
        of,
        part,
        parts,
        bytes,
    })
}

pub fn check_piece(part: u8, parts: u8, bytes: &[u8]) -> Result<(), FormatError> {
    if parts > MAX_PARTS || bytes.len() > MAX_PIECE {
        return Err(FormatError::TooLarge);
    }
    if part >= parts || bytes.is_empty() {
        return Err(FormatError::Invalid);
    }
    Ok(())
}
