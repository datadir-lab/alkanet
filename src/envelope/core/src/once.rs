// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Pictures and recordings that can be opened once.

use crate::bytes::{FormatError, Writer};
use crate::event::{self, Body, PICTURE, VOICE};
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

pub const ONCE: u8 = 17;

const fn can_open_once(kind: u8) -> bool {
    matches!(kind, PICTURE | VOICE)
}

pub fn write(body: &Body) -> Result<(u8, Vec<u8>), FormatError> {
    let (kind, content) = event::content(body)?;
    if !can_open_once(kind) {
        return Err(FormatError::Invalid);
    }
    Ok((ONCE, Writer::new().byte(kind).fixed(&content).finish()))
}

/// `None` if this is another kind of event.
pub fn read(kind: u8, content: &[u8]) -> Result<Option<Body>, FormatError> {
    if kind != ONCE {
        return Ok(None);
    }
    let (kind, content) = content.split_first().ok_or(FormatError::Invalid)?;
    if !can_open_once(*kind) {
        return Err(FormatError::Invalid);
    }
    let body = event::decode_body(*kind, String::new(), content)?;
    Ok(Some(Body::Once(Box::new(body))))
}
