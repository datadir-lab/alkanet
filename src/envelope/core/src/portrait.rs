// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The picture of the author, for the contacts whom they chose. See ADR-0062.

use crate::account_parts::ACCOUNT_PART;
use crate::bytes::FormatError;
use crate::event::Body;
use alloc::vec::Vec;

pub const PORTRAIT: u8 = 19;

/// The most bytes of the picture of the author.
pub const MAX_PORTRAIT: usize = 60_000;

/// A relay sees one large envelope, whatever the size of the picture or the part of an account.
const LARGEST_CLASS: usize = 65_536;

pub fn write(picture: &[u8]) -> Result<(u8, Vec<u8>), FormatError> {
    if picture.len() > MAX_PORTRAIT {
        return Err(FormatError::TooLarge);
    }
    Ok((PORTRAIT, picture.to_vec()))
}

/// `None` if this is another kind of event. Kinds 16, 17 and 18 never accept it inside.
pub fn read(kind: u8, content: &[u8]) -> Result<Option<Body>, FormatError> {
    if kind != PORTRAIT {
        return Ok(None);
    }
    if content.len() > MAX_PORTRAIT {
        return Err(FormatError::TooLarge);
    }
    Ok(Some(Body::Portrait(content.to_vec())))
}

/// The smallest size to which an event of this kind is padded.
pub const fn smallest_class(kind: u8) -> usize {
    if matches!(kind, PORTRAIT | ACCOUNT_PART) {
        LARGEST_CLASS
    } else {
        0
    }
}
