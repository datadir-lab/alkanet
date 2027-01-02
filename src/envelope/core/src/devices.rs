// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Events between the devices of accounts with more than one device. Older versions never receive them,
//! because they cannot have such an account. See `docs/specs/2026-12-26-several-devices.md`, section 5.

use crate::account_parts::MAX_JOINED;
use crate::bytes::{FormatError, Reader, Writer};
use crate::envelope::Address;
use crate::event::{self, Body, EventId, MAX_INVITE, MAX_NAME, PICTURE, TEXT, VOICE};
use crate::syncing::{self, Setting};
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

/// Keys with which a device of another account, or of our own, can start a session with the author's device.
pub const DEVICE_INVITE: u8 = 20;
/// A copy of what the author wrote in a chat, for the author's own other devices.
pub const OWN_COPY: u8 = 21;
/// The author has a new contact, told to the author's own other devices.
pub const CONTACT_ADDED: u8 = 22;
/// The author looked at these messages, told to the author's own other devices.
pub const READ: u8 = 24;
/// The author changed a setting of a chat, told to the author's own other devices.
pub const SETTINGS: u8 = 25;
/// The author deleted a chat, told to the author's own other devices.
pub const FORGOTTEN: u8 = 26;

/// How often a device invite may be passed on: by our device, then by theirs.
pub const MAX_HOPS: u8 = 2;

/// The longest account statement in a device invite, in bytes. It is the account's public key.
const MAX_INVITE_ACCOUNT: usize = 16_384;

/// The longest account in a contact for own devices: the longest that an account event holds. Larger ones than
/// fit one event travel in parts.
pub const MAX_CONTACT_ACCOUNT: usize = MAX_JOINED - 1;

/// What is around the account in a contact for own devices at most: chat, sized name, account size and meeting.
pub(crate) const CONTACT_ADDED_AROUND: usize = 33 + 4 + MAX_NAME + 4 + 8;

/// What the author writes in chats, and what its own devices show as written by it.
const fn can_be_copied(kind: u8) -> bool {
    matches!(kind, TEXT | PICTURE | VOICE | 11..=18)
}

/// An event between devices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Between {
    /// From a device of `account` (its recovery key), for the device `to`, which receives it or passes it on.
    /// `hops` counts how often it was passed on. The author's device receives at `relay` and `address`. With
    /// `keys`, the receiver may start a session with it; without, it answers an invite on a new session.
    Invite {
        to: [u8; 33],
        hops: u8,
        account: Vec<u8>,
        relay: String,
        address: Address,
        keys: Vec<u8>,
    },
    /// What the author wrote in the chat with `chat`, the identity of the device met first.
    OwnCopy { chat: [u8; 33], body: Box<Body> },
    /// The author has a new contact, met at `met` by the author's clock. `identity` defines the account bytes.
    ContactAdded {
        chat: [u8; 33],
        name: String,
        account: Vec<u8>,
        met: u64,
    },
    /// The author looked at these messages of the chat, at most [`MAX_READ`].
    Read { chat: [u8; 33], ids: Vec<EventId> },
    /// A new value of one setting of the chat, and its version: a counter per own device, sorted by device.
    Settings {
        chat: [u8; 33],
        setting: Setting,
        version: Vec<([u8; 33], u64)>,
    },
    /// The author deleted the chat at `at`, by the author's clock.
    Forgotten { chat: [u8; 33], at: u64 },
}

pub fn write(between: &Between) -> Result<(u8, Vec<u8>), FormatError> {
    Ok(match between {
        Between::Invite {
            to,
            hops,
            account,
            relay,
            address,
            keys,
        } => {
            let long = account.len() > MAX_INVITE_ACCOUNT || relay.len() > MAX_NAME;
            if long || keys.len() > MAX_INVITE || *hops > MAX_HOPS {
                return Err(FormatError::TooLarge);
            }
            let content = Writer::new().fixed(to).byte(*hops).sized(account);
            let content = content.sized(relay.as_bytes()).fixed(&address.0);
            (DEVICE_INVITE, content.sized(keys).finish())
        }
        Between::OwnCopy { chat, body } => {
            let (kind, content) = event::content(body)?;
            if !can_be_copied(kind) {
                return Err(FormatError::Invalid);
            }
            let copy = Writer::new().fixed(chat).byte(kind).fixed(&content);
            (OWN_COPY, copy.finish())
        }
        Between::ContactAdded {
            chat,
            name,
            account,
            met,
        } => {
            if name.len() > MAX_NAME || account.len() > MAX_CONTACT_ACCOUNT {
                return Err(FormatError::TooLarge);
            }
            let content = Writer::new().fixed(chat).sized(name.as_bytes());
            (CONTACT_ADDED, content.sized(account).number(*met).finish())
        }
        Between::Read { .. } | Between::Settings { .. } | Between::Forgotten { .. } => {
            syncing::write(between)?
        }
    })
}

/// `None` if this is another kind of event.
pub fn read(kind: u8, content: &[u8]) -> Result<Option<Body>, FormatError> {
    let mut reader = Reader::new(content);
    let between = match kind {
        DEVICE_INVITE => Between::Invite {
            to: reader.fixed()?,
            hops: reader.byte()?,
            account: reader.sized()?.to_vec(),
            relay: reader.text()?,
            address: Address(reader.fixed()?),
            keys: reader.sized()?.to_vec(),
        },
        OWN_COPY => {
            let chat = reader.fixed()?;
            let kind = reader.byte()?;
            if !can_be_copied(kind) {
                return Err(FormatError::Invalid);
            }
            let inner = reader.take(content.len().saturating_sub(34))?;
            let body = event::decode_body(kind, String::new(), inner)?;
            Between::OwnCopy {
                chat,
                body: Box::new(body),
            }
        }
        CONTACT_ADDED => Between::ContactAdded {
            chat: reader.fixed()?,
            name: reader.text()?,
            account: reader.sized()?.to_vec(),
            met: reader.number()?,
        },
        READ | SETTINGS | FORGOTTEN => syncing::read(kind, &mut reader)?,
        _ => return Ok(None),
    };
    reader.end()?;
    // Every event has one form, and limits hold both ways.
    if write(&between)?.1 != content {
        return Err(FormatError::Invalid);
    }
    Ok(Some(Body::Between(Box::new(between))))
}
