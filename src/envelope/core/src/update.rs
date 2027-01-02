// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A text or picture for chosen contacts, which stays one day. Each of them gets a copy of their own. See ADR-0066.

use crate::bytes::{FormatError, Writer};
use crate::event::{self, Body, PICTURE, TEXT};
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

pub const UPDATE: u8 = 27;

/// Nothing else can be inside, so an update cannot disappear later, open once or be forwarded.
const fn can_be_update(kind: u8) -> bool {
    matches!(kind, TEXT | PICTURE)
}

pub fn write(body: &Body) -> Result<(u8, Vec<u8>), FormatError> {
    let (kind, content) = event::content(body)?;
    if !can_be_update(kind) {
        return Err(FormatError::Invalid);
    }
    let update = Writer::new().byte(kind).fixed(&content);
    Ok((UPDATE, update.finish()))
}

/// `None` if this is another kind of event.
pub fn read(kind: u8, content: &[u8]) -> Result<Option<Body>, FormatError> {
    if kind != UPDATE {
        return Ok(None);
    }
    let (kind, content) = content.split_first().ok_or(FormatError::Invalid)?;
    if !can_be_update(*kind) {
        return Err(FormatError::Invalid);
    }
    let body = event::decode_body(*kind, String::new(), content)?;
    Ok(Some(Body::Update(Box::new(body))))
}
