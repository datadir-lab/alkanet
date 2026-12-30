// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What was said or done. Only members of a chat see events.

use crate::about::About;
use crate::bytes::{FormatError, Reader, Writer, utf8};
use crate::envelope::Address;
use crate::forwarded;
use crate::life::{self, Life};
use crate::newer;
use crate::once;
use crate::padding;
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

/// Events without [`Lists`]. Still written to contacts whose account we do not know yet, and still read.
const VERSION: u8 = 1;
/// Events that name the device lists that their author knows.
const WITH_LISTS: u8 = 2;
pub const TEXT: u8 = 1;
const DELIVERED: u8 = 2;
/// 3 was a first message without an account.
const HELLO: u8 = 4;
const ACCOUNT: u8 = 5;
const NAME: u8 = 6;
const SUGGEST: u8 = 7;
const AGREE: u8 = 8;
pub const PICTURE: u8 = 9;
pub const VOICE: u8 = 10;

/// The longest name in bytes.
pub const MAX_NAME: usize = 400;

/// The longest invite inside an event, in bytes.
pub const MAX_INVITE: usize = 16_384;

/// The longest text in bytes.
pub const MAX_TEXT: usize = 60_000;

/// The longest piece of a picture in bytes.
pub const MAX_PIECE: usize = 60_000;

/// The most pieces that a picture can have.
pub const MAX_PARTS: u8 = 16;

/// Identifies an event, however often and by whichever route it arrives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct EventId(pub [u8; 16]);

/// What is too large for one event, and travels in pieces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Media {
    Picture,
    Voice,
}

impl Media {
    const fn kind(self) -> u8 {
        match self {
            Self::Picture => PICTURE,
            Self::Voice => VOICE,
        }
    }
}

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub id: EventId,
    /// Milliseconds since 1970, according to the sender.
    pub at: u64,
    /// `None` until both sides know each other's account, and in events from older versions.
    pub lists: Option<Lists>,
    pub body: Body,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Body {
    Text(String),
    /// The other device has the events with these IDs.
    Delivered(Vec<EventId>),
    /// The first message to someone: a chosen name, the relay and mailbox for answers, and our account.
    Hello {
        name: String,
        relay: String,
        reply_to: Address,
        account: Vec<u8>,
    },
    /// Our account, or news about it. `identity` defines the bytes.
    Account(Vec<u8>),
    /// What the author calls themselves from now on. Empty if they do not want to say it any more.
    Name(String),
    /// The author wants us to meet someone. The invite is empty if they have to agree after us.
    Suggest {
        number: [u8; 16],
        name: String,
        invite: String,
    },
    /// We agree to a suggestion, and this invite is for the other person.
    Agree {
        number: [u8; 16],
        invite: String,
    },
    /// A piece of a picture or a recording. The pieces share the ID under which it is shown and confirmed.
    Piece {
        media: Media,
        of: EventId,
        /// Counted from 0.
        part: u8,
        parts: u8,
        bytes: Vec<u8>,
    },
    /// Something about a message that was sent before.
    About {
        of: EventId,
        what: About,
    },
    /// The author wants messages in this chat to disappear after this time, or not at all.
    Timer(Option<Life>),
    /// A text, answer or piece that disappears after this time.
    Brief {
        life: Life,
        body: Box<Self>,
    },
    /// A piece of something that is deleted when it is opened.
    Once(Box<Self>),
    /// A text or piece that someone else wrote.
    Forwarded(Box<Self>),
    /// From a newer version. The sender wrote the fallback text for this case.
    Unknown {
        fallback: String,
    },
}

impl Event {
    /// Encodes and pads the event, ready to be encrypted.
    ///
    /// # Errors
    /// If the text is too long, or the event is of a kind that only newer versions can write.
    pub fn encode(&self) -> Result<Vec<u8>, FormatError> {
        let (kind, content) = content(&self.body)?;
        let version = if self.lists.is_some() {
            WITH_LISTS
        } else {
            VERSION
        };
        let event = Writer::new()
            .byte(version)
            .fixed(&self.id.0)
            .number(self.at);
        let event = match self.lists {
            Some(Lists { yours, mine }) => event
                .number(yours.term)
                .number(yours.number)
                .number(mine.term)
                .number(mine.number),
            None => event,
        };
        let event = event.byte(kind).sized(b"").sized(&content);
        padding::pad(&event.finish())
    }

    /// # Errors
    /// If the bytes are not exactly one padded event.
    pub fn decode(padded: &[u8]) -> Result<Self, FormatError> {
        let mut reader = Reader::new(padding::unpad(padded)?);
        let version = reader.byte()?;
        if version != VERSION && version != WITH_LISTS {
            return Err(FormatError::UnknownVersion(version));
        }
        let id = EventId(reader.fixed()?);
        let at = reader.number()?;
        let lists = if version == WITH_LISTS {
            let mut known = || -> Result<Known, FormatError> {
                Ok(Known {
                    term: reader.number()?,
                    number: reader.number()?,
                })
            };
            Some(Lists {
                yours: known()?,
                mine: known()?,
            })
        } else {
            None
        };
        let kind = reader.byte()?;
        let fallback = reader.text()?;
        let content = reader.sized()?;
        reader.end()?;
        let body = decode_body(kind, fallback, content)?;
        Ok(Self {
            id,
            at,
            lists,
            body,
        })
    }
}

/// The kind of an event, and what it says.
pub fn content(body: &Body) -> Result<(u8, Vec<u8>), FormatError> {
    Ok(match body {
        Body::Text(text) if text.len() > MAX_TEXT => return Err(FormatError::TooLarge),
        Body::Text(text) => (TEXT, text.as_bytes().to_vec()),
        Body::Delivered(ids) if ids.is_empty() => return Err(FormatError::Invalid),
        Body::Delivered(ids) => (DELIVERED, ids.iter().flat_map(|id| id.0).collect()),
        Body::Hello {
            name,
            relay,
            reply_to,
            account,
        } => {
            let content = Writer::new().fixed(&reply_to.0).sized(relay.as_bytes());
            let content = content.sized(name.as_bytes()).sized(account);
            (HELLO, content.finish())
        }
        Body::Account(account) => (ACCOUNT, account.clone()),
        Body::Name(name) if name.len() > MAX_NAME => return Err(FormatError::TooLarge),
        Body::Name(name) => (NAME, name.as_bytes().to_vec()),
        Body::Suggest {
            number,
            name,
            invite,
        } => (SUGGEST, suggestion(number, name, invite)?),
        Body::Agree { number, invite } => (AGREE, suggestion(number, "", invite)?),
        Body::Piece {
            media,
            of,
            part,
            parts,
            bytes,
        } => {
            check_piece(*part, *parts, bytes)?;
            let content = Writer::new().fixed(&of.0).byte(*part).byte(*parts);
            (media.kind(), content.fixed(bytes).finish())
        }
        Body::About { of, what } => what.write(*of)?,
        Body::Timer(life) => life::write_timer(*life),
        Body::Brief { life, body } => life::write_brief(*life, body)?,
        Body::Once(body) => once::write(body)?,
        Body::Forwarded(body) => forwarded::write(body)?,
        Body::Unknown { .. } => return Err(FormatError::Invalid),
    })
}

pub fn decode_body(kind: u8, fallback: String, content: &[u8]) -> Result<Body, FormatError> {
    let mut reader = Reader::new(content);
    let body = match kind {
        TEXT => Body::Text(utf8(reader.take(content.len())?)?),
        NAME if content.len() > MAX_NAME => return Err(FormatError::TooLarge),
        NAME => Body::Name(utf8(reader.take(content.len())?)?),
        DELIVERED => {
            let mut ids = [EventId(reader.fixed()?)].to_vec();
            while !reader.is_empty() {
                ids.push(EventId(reader.fixed()?));
            }
            Body::Delivered(ids)
        }
        HELLO => Body::Hello {
            reply_to: Address(reader.fixed()?),
            relay: reader.text()?,
            name: reader.text()?,
            account: reader.sized()?.to_vec(),
        },
        ACCOUNT => Body::Account(reader.take(content.len())?.to_vec()),
        PICTURE => read_piece(Media::Picture, &mut reader, content.len())?,
        VOICE => read_piece(Media::Voice, &mut reader, content.len())?,
        SUGGEST | AGREE => {
            let (number, name) = (reader.fixed()?, reader.text()?);
            let invite = reader.text()?;
            if suggestion(&number, &name, &invite)? != content {
                return Err(FormatError::Invalid);
            }
            match (kind, name.is_empty()) {
                (SUGGEST, _) => Body::Suggest {
                    number,
                    name,
                    invite,
                },
                (_, true) => Body::Agree { number, invite },
                _ => return Err(FormatError::Invalid),
            }
        }
        _ => {
            let Some(body) = newer::read(kind, content)? else {
                return Ok(Body::Unknown { fallback });
            };
            reader.take(content.len())?;
            body
        }
    };
    if !fallback.is_empty() {
        // Would be dropped silently, and could hide something.
        return Err(FormatError::Invalid);
    }
    reader.end()?;
    Ok(body)
}

/// Both kinds have the same parts. Only a suggestion has a name.
fn suggestion(number: &[u8; 16], name: &str, invite: &str) -> Result<Vec<u8>, FormatError> {
    if name.len() > MAX_NAME || invite.len() > MAX_INVITE {
        return Err(FormatError::TooLarge);
    }
    let content = Writer::new().fixed(number).sized(name.as_bytes());
    Ok(content.sized(invite.as_bytes()).finish())
}

fn read_piece(media: Media, reader: &mut Reader<'_>, length: usize) -> Result<Body, FormatError> {
    let of = EventId(reader.fixed()?);
    let (part, parts) = (reader.byte()?, reader.byte()?);
    let bytes = reader.take(length - 18)?.to_vec();
    check_piece(part, parts, &bytes)?;
    Ok(Body::Piece {
        media,
        of,
        part,
        parts,
        bytes,
    })
}

fn check_piece(part: u8, parts: u8, bytes: &[u8]) -> Result<(), FormatError> {
    if parts > MAX_PARTS || bytes.len() > MAX_PIECE {
        return Err(FormatError::TooLarge);
    }
    if part >= parts || bytes.is_empty() {
        return Err(FormatError::Invalid);
    }
    Ok(())
}

#[cfg(test)]
#[path = "event_tests.rs"]
mod tests;
