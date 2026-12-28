// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What is said about a message that was sent before.

use crate::bytes::{FormatError, Reader, Writer};
use crate::event::{Body, EventId, MAX_TEXT};
use alloc::string::String;
use alloc::vec::Vec;

pub const REPLY: u8 = 11;
const REACTION: u8 = 12;
const CHANGE: u8 = 13;
const TAKEN_BACK: u8 = 14;

/// The longest reaction in bytes. Some signs consist of many characters.
pub const MAX_REACTION: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum About {
    Reply(String),
    /// Replaces the last one of the same person. Empty to take it back.
    Reaction(String),
    /// The new text of the author's own message.
    Change(String),
    /// The author does not want it to be read any more.
    TakenBack,
}

impl About {
    /// The kind of event, and its content.
    pub(crate) fn write(&self, of: EventId) -> Result<(u8, Vec<u8>), FormatError> {
        let (kind, text, most) = match self {
            Self::Reply(text) => (REPLY, text.as_str(), MAX_TEXT),
            Self::Reaction(sign) => (REACTION, sign.as_str(), MAX_REACTION),
            Self::Change(text) => (CHANGE, text.as_str(), MAX_TEXT),
            Self::TakenBack => (TAKEN_BACK, "", 0),
        };
        if text.len() > most {
            return Err(FormatError::TooLarge);
        }
        let content = Writer::new().fixed(&of.0).fixed(text.as_bytes());
        Ok((kind, content.finish()))
    }

    /// `None` if this is another kind of event.
    pub(crate) fn read(kind: u8, content: &[u8]) -> Result<Option<Body>, FormatError> {
        if !(REPLY..=TAKEN_BACK).contains(&kind) {
            return Ok(None);
        }
        let mut reader = Reader::new(content);
        let of = EventId(reader.fixed()?);
        let text = reader.take(content.len() - of.0.len())?.to_vec();
        let text = String::from_utf8(text).map_err(|_| FormatError::Invalid)?;
        let what = match kind {
            REPLY => Self::Reply(text),
            REACTION => Self::Reaction(text),
            CHANGE => Self::Change(text),
            _ if text.is_empty() => Self::TakenBack,
            _ => return Err(FormatError::Invalid),
        };
        what.write(of)?;
        Ok(Some(Body::About { of, what }))
    }
}
