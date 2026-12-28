// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Messages that disappear, and the wish for them.

use crate::about::REPLY;
use crate::bytes::{FormatError, Reader, Writer};
use crate::event::{self, Body, PICTURE, TEXT, VOICE};
use crate::forwarded::FORWARDED;
use crate::once::ONCE;
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

const TIMER: u8 = 15;
const BRIEF: u8 = 16;

/// How long a message stays. There are only a few, so that a choice does not identify anyone. The numbers are sent
/// and saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Life {
    Day = 1,
    Week = 2,
    Quarter = 3,
}

impl Life {
    pub const ALL: [Self; 3] = [Self::Day, Self::Week, Self::Quarter];

    #[must_use]
    pub const fn milliseconds(self) -> u64 {
        let days = match self {
            Self::Day => 1,
            Self::Week => 7,
            Self::Quarter => 90,
        };
        days * 24 * 3_600_000
    }

    /// 0 stands for messages that stay.
    #[must_use]
    pub fn number(life: Option<Self>) -> u8 {
        life.map_or(0, |life| life as u8)
    }

    /// # Errors
    /// If there is no such number.
    pub fn read(reader: &mut Reader<'_>) -> Result<Option<Self>, FormatError> {
        match reader.byte()? {
            0 => Ok(None),
            number => {
                let mut all = Self::ALL.into_iter();
                let life = all.find(|life| *life as u8 == number);
                life.map(Some).ok_or(FormatError::Invalid)
            }
        }
    }
}

/// Only what is shown in a chat can disappear. This also keeps one from being inside another.
const fn can_disappear(kind: u8) -> bool {
    matches!(kind, TEXT | REPLY | PICTURE | VOICE | ONCE | FORWARDED)
}

pub fn write_timer(life: Option<Life>) -> (u8, Vec<u8>) {
    (TIMER, [Life::number(life)].to_vec())
}

pub fn write_brief(life: Life, body: &Body) -> Result<(u8, Vec<u8>), FormatError> {
    let (kind, content) = event::content(body)?;
    if !can_disappear(kind) {
        return Err(FormatError::Invalid);
    }
    let brief = Writer::new().byte(life as u8).byte(kind).fixed(&content);
    Ok((BRIEF, brief.finish()))
}

/// `None` if this is another kind of event.
pub fn read(kind: u8, content: &[u8]) -> Result<Option<Body>, FormatError> {
    if !matches!(kind, TIMER | BRIEF) {
        return Ok(None);
    }
    let mut reader = Reader::new(content);
    let life = Life::read(&mut reader)?;
    if kind == TIMER {
        reader.end()?;
        return Ok(Some(Body::Timer(life)));
    }
    let (life, kind) = (life.ok_or(FormatError::Invalid)?, reader.byte()?);
    if !can_disappear(kind) {
        return Err(FormatError::Invalid);
    }
    let body = event::decode_body(kind, String::new(), reader.take(content.len() - 2)?)?;
    Ok(Some(Body::Brief {
        life,
        body: Box::new(body),
    }))
}
