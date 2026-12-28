// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What the author passes on, and did not write.

use crate::bytes::{FormatError, Writer};
use crate::event::{self, Body, PICTURE, TEXT, VOICE};
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

pub const FORWARDED: u8 = 18;

/// Nothing says from whom it is.
const fn can_be_forwarded(kind: u8) -> bool {
    matches!(kind, TEXT | PICTURE | VOICE)
}

pub fn write(body: &Body) -> Result<(u8, Vec<u8>), FormatError> {
    let (kind, content) = event::content(body)?;
    if !can_be_forwarded(kind) {
        return Err(FormatError::Invalid);
    }
    let forwarded = Writer::new().byte(kind).fixed(&content);
    Ok((FORWARDED, forwarded.finish()))
}

/// `None` if this is another kind of event.
pub fn read(kind: u8, content: &[u8]) -> Result<Option<Body>, FormatError> {
    if kind != FORWARDED {
        return Ok(None);
    }
    let (kind, content) = content.split_first().ok_or(FormatError::Invalid)?;
    if !can_be_forwarded(*kind) {
        return Err(FormatError::Invalid);
    }
    let body = event::decode_body(*kind, String::new(), content)?;
    Ok(Some(Body::Forwarded(Box::new(body))))
}
