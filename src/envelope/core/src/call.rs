// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Messages about a call (ADR-0061). They travel in the chat like any other event, so nothing about a call leaves
//! the chat before the other side answers.

use crate::bytes::FormatError;
use crate::event::Body;
use alloc::vec::Vec;

pub const CALL: u8 = 19;

/// The longest message about a call. An offer is the longest, with 81 bytes.
const MAX_CALL: usize = 128;

pub fn write(signal: &[u8]) -> Result<(u8, Vec<u8>), FormatError> {
    if signal.is_empty() {
        return Err(FormatError::Invalid);
    }
    if signal.len() > MAX_CALL {
        return Err(FormatError::TooLarge);
    }
    Ok((CALL, signal.to_vec()))
}

/// `None` if this is another kind of event.
pub fn read(kind: u8, content: &[u8]) -> Result<Option<Body>, FormatError> {
    if kind != CALL {
        return Ok(None);
    }
    write(content)?;
    Ok(Some(Body::Call(content.to_vec())))
}
