// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The device lists that the author of an event knows. See the spec about several devices, section 3.

use crate::bytes::{FormatError, Reader, Writer};
use crate::event::EventId;

/// Events without [`Lists`]. Still written to contacts whose account we do not know yet, and still read.
const VERSION: u8 = 1;
/// Events that name the device lists that their author knows.
const WITH_LISTS: u8 = 2;

/// Which device list of an account someone knows: its term, and the number of the list in that term. A higher
/// term is newer whatever the number.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Known {
    pub term: u64,
    pub number: u64,
}

/// The device lists that the author of an event knows, so that whoever is behind notices it even when a relay
/// drops the messages that carry a new list. Only a signed list changes what anyone knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lists {
    /// The newest list of the reader's account that the author has.
    pub yours: Known,
    /// The author's own newest list.
    pub mine: Known,
}

pub const fn version(lists: Option<Lists>) -> u8 {
    if lists.is_some() { WITH_LISTS } else { VERSION }
}

pub fn write(writer: Writer, lists: Option<Lists>) -> Writer {
    match lists {
        Some(Lists { yours, mine }) => writer
            .number(yours.term)
            .number(yours.number)
            .number(mine.term)
            .number(mine.number),
        None => writer,
    }
}

/// Reads the version, the ID, the time and the lists that version 2 adds.
pub fn read_start(reader: &mut Reader<'_>) -> Result<(EventId, u64, Option<Lists>), FormatError> {
    let version = match reader.byte()? {
        version @ (VERSION | WITH_LISTS) => version,
        version => return Err(FormatError::UnknownVersion(version)),
    };
    let (id, at) = (EventId(reader.fixed()?), reader.number()?);
    if version != WITH_LISTS {
        return Ok((id, at, None));
    }
    let mut known = || -> Result<Known, FormatError> {
        Ok(Known {
            term: reader.number()?,
            number: reader.number()?,
        })
    };
    Ok((
        id,
        at,
        Some(Lists {
            yours: known()?,
            mine: known()?,
        }),
    ))
}
