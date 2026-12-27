// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What was said or done. Only members of a chat see events.

use crate::bytes::{FormatError, Reader, Writer};
use crate::envelope::Address;
use crate::padding;
use alloc::string::String;
use alloc::vec::Vec;

const VERSION: u8 = 1;
const TEXT: u8 = 1;
const DELIVERED: u8 = 2;
/// 3 was a first message without an account.
const HELLO: u8 = 4;
const ACCOUNT: u8 = 5;
const NAME: u8 = 6;
const SUGGEST: u8 = 7;
const AGREE: u8 = 8;

/// The longest name in bytes.
pub const MAX_NAME: usize = 400;

/// The longest invite inside an event, in bytes.
pub const MAX_INVITE: usize = 16_384;

/// The longest text in bytes.
pub const MAX_TEXT: usize = 60_000;

/// Identifies an event, however often and by whichever route it arrives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct EventId(pub [u8; 16]);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub id: EventId,
    /// Milliseconds since 1970, according to the sender.
    pub at: u64,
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
        let (kind, content) = match &self.body {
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
            Body::Unknown { .. } => return Err(FormatError::Invalid),
        };
        let event = Writer::new()
            .byte(VERSION)
            .fixed(&self.id.0)
            .number(self.at)
            .byte(kind)
            .sized(b"")
            .sized(&content);
        padding::pad(&event.finish())
    }

    /// # Errors
    /// If the bytes are not exactly one padded event.
    pub fn decode(padded: &[u8]) -> Result<Self, FormatError> {
        let mut reader = Reader::new(padding::unpad(padded)?);
        reader.version(VERSION)?;
        let id = EventId(reader.fixed()?);
        let at = reader.number()?;
        let kind = reader.byte()?;
        let fallback = reader.text()?;
        let content = reader.sized()?;
        reader.end()?;
        let body = decode_body(kind, fallback, content)?;
        Ok(Self { id, at, body })
    }
}

fn decode_body(kind: u8, fallback: String, content: &[u8]) -> Result<Body, FormatError> {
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
        _ => return Ok(Body::Unknown { fallback }),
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

fn utf8(bytes: &[u8]) -> Result<String, FormatError> {
    String::from_utf8(bytes.to_vec()).map_err(|_| FormatError::Invalid)
}

#[cfg(test)]
mod tests {
    use super::{Body, Event, EventId, MAX_TEXT};
    use crate::{Address, FormatError, Writer, padding};
    use alloc::{string::ToString, vec::Vec};

    fn event(body: Body) -> Event {
        Event {
            id: EventId([1; 16]),
            at: 1_766_700_000_000,
            body,
        }
    }

    /// An event as another version could write it.
    fn with_fallback(version: u8, kind: u8, fallback: &str, content: &[u8]) -> Vec<u8> {
        let event = Writer::new()
            .byte(version)
            .fixed(&[1; 16])
            .number(5)
            .byte(kind);
        padding::pad(&event.sized(fallback.as_bytes()).sized(content).finish()).unwrap()
    }

    fn raw(version: u8, kind: u8, content: &[u8]) -> Vec<u8> {
        with_fallback(version, kind, "", content)
    }

    #[test]
    fn every_kind_survives_a_round_trip() {
        for body in [
            Body::Text("Ahoj, čo robíš? 🌿".to_string()),
            Body::Text(alloc::string::String::new()),
            Body::Text("x".repeat(MAX_TEXT)),
            Body::Delivered([EventId([2; 16])].to_vec()),
            Body::Delivered([EventId([2; 16]), EventId([3; 16])].to_vec()),
            Body::Hello {
                name: "Ana".to_string(),
                relay: "relay.example:4600".to_string(),
                reply_to: Address([3; 32]),
                account: [4; 300].to_vec(),
            },
            Body::Account([5; 300].to_vec()),
            Body::Name("Ana".to_string()),
            Body::Name(alloc::string::String::new()),
            Body::Suggest {
                number: [6; 16],
                name: "Ben".to_string(),
                invite: "alkanet:".to_string(),
            },
            Body::Agree {
                number: [7; 16],
                invite: "alkanet:".to_string(),
            },
        ] {
            let event = event(body);
            assert_eq!(Event::decode(&event.encode().unwrap()), Ok(event));
        }
    }

    #[test]
    fn short_texts_have_the_same_length() {
        let length = |text: &str| event(Body::Text(text.to_string())).encode().unwrap().len();
        assert_eq!(
            length("yes"),
            length("I will be there at eight, bring the banner")
        );
    }

    #[test]
    fn shows_the_fallback_of_unknown_kinds() {
        let fallback = "a poll".to_string();
        let decoded = Event::decode(&with_fallback(1, 200, "a poll", b"anything")).unwrap();
        assert_eq!(decoded.body, Body::Unknown { fallback });
        assert_eq!(decoded.encode(), Err(FormatError::Invalid));
    }

    #[test]
    fn rejects_what_it_should() {
        let hidden_fallback = with_fallback(1, 1, "hidden", b"hi");
        let named = [&[0; 19][..], &[1, b'a', 0, 0, 0, 0]].concat();
        for (bytes, error) in [
            (raw(2, 1, b"hi"), FormatError::UnknownVersion(2)),
            (raw(1, 1, &[0xFF]), FormatError::Invalid),
            (hidden_fallback, FormatError::Invalid),
            (raw(1, 2, &[0; 15]), FormatError::WrongLength),
            (raw(1, 2, &[0; 17]), FormatError::WrongLength),
            (raw(1, 4, &[0; 43]), FormatError::WrongLength),
            (raw(1, 6, &[0xFF]), FormatError::Invalid),
            (raw(1, 6, &[b'a'; 401]), FormatError::TooLarge),
            (raw(1, 7, &[0; 23]), FormatError::WrongLength),
            (raw(1, 8, &named), FormatError::Invalid),
        ] {
            assert_eq!(Event::decode(&bytes), Err(error));
        }
        let long = event(Body::Text("x".repeat(MAX_TEXT + 1)));
        assert_eq!(long.encode(), Err(FormatError::TooLarge));
    }
}
