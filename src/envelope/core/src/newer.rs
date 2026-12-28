// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Finds the file that knows a kind of event.

use crate::about::About;
use crate::bytes::FormatError;
use crate::event::Body;
use crate::{life, once};

/// The kinds that have their own files. `None` if we know none like this.
pub fn read(kind: u8, content: &[u8]) -> Result<Option<Body>, FormatError> {
    if let Some(body) = About::read(kind, content)? {
        return Ok(Some(body));
    }
    let brief = life::read(kind, content)?;
    brief.map_or_else(|| once::read(kind, content), |body| Ok(Some(body)))
}
