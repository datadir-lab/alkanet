// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What was said or done. Only members of a chat see events.

use crate::about::About;
use crate::account_parts::{self, AccountPart};
use crate::bytes::{FormatError, Reader, Writer, utf8};
use crate::chain::Chain;
use crate::devices::{self, Between};
use crate::envelope::Address;
use crate::life::{self, Life};
use crate::lists::{self, Lists};
use crate::pieces::{check_piece, read_piece};
use crate::{call, forwarded, newer, once, padding, portrait, update};
use alloc::{boxed::Box, string::String, vec::Vec};

pub const TEXT: u8 = 1;
const DELIVERED: u8 = 2;
/// 3 was a first message without an account.
pub const HELLO: u8 = 4;
pub const ACCOUNT: u8 = 5;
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub id: EventId,
    /// Milliseconds since 1970, according to the sender.
    pub at: u64,
    /// `None` until both sides know each other's account, and in events from older versions.
    pub lists: Option<Lists>,
    /// Where it stands in its author's chain to the reader's account (ADR-0072). Only with `lists`.
    pub chain: Option<Chain>,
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
    /// An offer, answer or hang-up of a call. `src/calls` defines the bytes.
    Call(Vec<u8>),
    /// The picture of the author, a JPEG, for this contact only. Empty if they should forget it (ADR-0062).
    Portrait(Vec<u8>),
    /// A text or a piece of a picture for chosen contacts, which stays one day.
    Update(Box<Self>),
    /// Between the devices of accounts with more than one device.
    Between(Box<Between>),
    /// A part of a hello or an account too large for one event.
    AccountPart(AccountPart),
    /// From a newer version. The sender wrote the fallback text for this case.
    Unknown {
        fallback: String,
    },
}

impl Event {
    /// Encodes and pads the event, ready to be encrypted.
    ///
    /// # Errors
    /// If the text is too long, the event is of a kind that only newer versions can write, or it has a chain
    /// without lists.
    pub fn encode(&self) -> Result<Vec<u8>, FormatError> {
        let (kind, content) = content(&self.body)?;
        let event = Writer::new().byte(lists::version(self.lists, self.chain)?);
        let event = event.fixed(&self.id.0).number(self.at);
        let event = lists::write(event, self.lists, self.chain);
        let event = event.byte(kind).sized(b"").sized(&content);
        padding::pad(&event.finish(), portrait::smallest_class(kind))
    }

    /// # Errors
    /// If the bytes are not exactly one padded event.
    pub fn decode(padded: &[u8]) -> Result<Self, FormatError> {
        let event = padding::unpad(padded)?;
        let mut reader = Reader::new(event);
        let (id, at, lists, chain) = lists::read_start(&mut reader)?;
        let kind = reader.byte()?;
        let fallback = reader.text()?;
        let content = reader.sized()?;
        reader.end()?;
        // Every event has one form: the size that `pad` gives it, never a larger one.
        if padding::class(event.len(), portrait::smallest_class(kind)) != Ok(padded.len()) {
            return Err(FormatError::Invalid);
        }
        let body = decode_body(kind, fallback, content)?;
        Ok(Self {
            id,
            at,
            lists,
            chain,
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
        Body::Call(signal) => call::write(signal)?,
        Body::Portrait(picture) => portrait::write(picture)?,
        Body::Update(body) => update::write(body)?,
        Body::Between(between) => devices::write(between)?,
        Body::AccountPart(part) => account_parts::write(part)?,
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

#[cfg(test)]
#[path = "event_tests.rs"]
mod tests;
