// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Finds the file that knows a kind of event.

use crate::about::About;
use crate::bytes::FormatError;
use crate::event::Body;
use crate::{account_parts, call, devices, forwarded, life, once, portrait};

/// The kinds that have their own files. `None` if we know none like this.
pub fn read(kind: u8, content: &[u8]) -> Result<Option<Body>, FormatError> {
    if let Some(body) = About::read(kind, content)? {
        return Ok(Some(body));
    }
    if let Some(body) = life::read(kind, content)? {
        return Ok(Some(body));
    }
    if let Some(body) = call::read(kind, content)? {
        return Ok(Some(body));
    }
    if let Some(body) = portrait::read(kind, content)? {
        return Ok(Some(body));
    }
    if let Some(body) = devices::read(kind, content)? {
        return Ok(Some(body));
    }
    if let Some(body) = account_parts::read(kind, content)? {
        return Ok(Some(body));
    }
    let once = once::read(kind, content)?;
    once.map_or_else(|| forwarded::read(kind, content), |body| Ok(Some(body)))
}
