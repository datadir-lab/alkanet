// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The device lists that the author of an event knows. See the spec about several devices, section 3.

use crate::bytes::{FormatError, Reader, Writer};
use crate::chain::Chain;
use crate::event::EventId;

/// Events without [`Lists`]. Still written to contacts whose account we do not know yet, and still read.
const VERSION: u8 = 1;
/// Events that name the device lists that their author knows.
const WITH_LISTS: u8 = 2;
/// Events that also say where they stand in their author's chain (ADR-0072).
const WITH_CHAIN: u8 = 3;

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

/// The version of an event. A chain needs lists: version 3 is version 2 with a chain.
pub fn version(lists: Option<Lists>, chain: Option<Chain>) -> Result<u8, FormatError> {
    match (lists, chain) {
        (None, None) => Ok(VERSION),
        (Some(_), None) => Ok(WITH_LISTS),
        (Some(_), Some(_)) => Ok(WITH_CHAIN),
        (None, Some(_)) => Err(FormatError::Invalid),
    }
}

pub fn write(writer: Writer, lists: Option<Lists>, chain: Option<Chain>) -> Writer {
    let writer = match lists {
        Some(Lists { yours, mine }) => writer
            .number(yours.term)
            .number(yours.number)
            .number(mine.term)
            .number(mine.number),
        None => writer,
    };
    match chain {
        Some(chain) => chain.write(writer),
        None => writer,
    }
}

/// The start of every event: its ID, time, lists (version 2) and chain (version 3).
pub type Start = (EventId, u64, Option<Lists>, Option<Chain>);

/// Reads the version, the ID, the time, the lists that version 2 adds and the chain that version 3 adds.
pub fn read_start(reader: &mut Reader<'_>) -> Result<Start, FormatError> {
    let version = match reader.byte()? {
        version @ (VERSION | WITH_LISTS | WITH_CHAIN) => version,
        version => return Err(FormatError::UnknownVersion(version)),
    };
    let (id, at) = (EventId(reader.fixed()?), reader.number()?);
    if version == VERSION {
        return Ok((id, at, None, None));
    }
    let mut known = || -> Result<Known, FormatError> {
        Ok(Known {
            term: reader.number()?,
            number: reader.number()?,
        })
    };
    let lists = Lists {
        yours: known()?,
        mine: known()?,
    };
    let chain = if version == WITH_CHAIN {
        Some(Chain::read(reader)?)
    } else {
        None
    };
    Ok((id, at, Some(lists), chain))
}
