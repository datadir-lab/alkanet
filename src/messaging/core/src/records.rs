// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What is saved, as places and bytes. Adapters need no more than this.

use crate::contact::State;
use alkanet_crypto_core::Identity;
use alkanet_envelope_core::{Address, FormatError, Reader, Writer};
use alkanet_routes_core::Mode;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

const VERSION: u8 = 1;
/// The kind of record of a piece.
const PIECE: u8 = 12;

/// Where a record belongs.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    /// The chat that this is part of, or `None` for the device itself.
    pub chat: Option<Identity>,
    pub key: Vec<u8>,
}

impl Place {
    /// Whether a piece of a picture or a recording belongs here. A store needs not return its value when it
    /// opens, because [`Store::read`] gets it when it is needed (ADR-0054).
    #[must_use]
    pub fn is_piece(&self) -> bool {
        self.chat.is_some() && self.key.first() == Some(&PIECE)
    }
}

/// Everything that is saved. It contains private keys and messages.
pub type Records = BTreeMap<Place, Vec<u8>>;

/// What has to be saved. Apply it in this order.
#[derive(Default)]
pub struct Changes {
    /// Chats to delete, together with whatever could still decrypt them.
    pub forgotten: Vec<Identity>,
    /// New values, or `None` for records to delete.
    pub records: BTreeMap<Place, Option<Vec<u8>>>,
}

impl Changes {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.forgotten.is_empty() && self.records.is_empty()
    }

    /// Makes the changes in memory.
    pub fn apply(&self, saved: &mut Records) {
        let forgotten = |place: &Place| {
            place
                .chat
                .is_some_and(|chat| self.forgotten.contains(&chat))
        };
        saved.retain(|place, _| !forgotten(place));
        for (place, value) in &self.records {
            match value {
                Some(value) => saved.insert(place.clone(), value.clone()),
                None => saved.remove(place),
            };
        }
    }
}

/// Why something was not saved, for people. It says nothing about content.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotSaved(pub String);

/// Keeps records when the app is closed.
pub trait Store {
    /// Saves all changes or none, and returns once they would survive a power failure. The only exception:
    /// a chat may already be forgotten if this fails or is interrupted. Saving the same changes again is safe.
    ///
    /// # Errors
    /// If they could not be saved. The device must not send anything then.
    fn save(&mut self, changes: &Changes) -> Result<(), NotSaved>;

    /// The value that was saved in a place, or `None` if there is none, or it cannot be read now.
    ///
    /// # Errors
    /// If the store could not be read.
    fn read(&mut self, place: &Place) -> Result<Option<Vec<u8>>, NotSaved>;
}

/// Keeps records in memory, until it is dropped.
impl Store for Records {
    fn save(&mut self, changes: &Changes) -> Result<(), NotSaved> {
        changes.apply(self);
        Ok(())
    }

    fn read(&mut self, place: &Place) -> Result<Option<Vec<u8>>, NotSaved> {
        Ok(self.get(place).cloned())
    }
}

/// The kinds of records. Within a chat, restoring follows this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    Profile,
    /// The identity and unused private keys.
    Keys,
    /// Our own account, without its recovery key.
    Account,
    /// Apart from the rest, because it can be written down and deleted one day.
    Recovery,
    Contact(Identity),
    Session(Identity),
    /// A mailbox, and the contact who writes to it.
    Mailbox(Option<Identity>, Address),
    /// The mailbox of a public address.
    Public(Address),
    /// Someone whom we look for at a public address.
    Search(Address),
    /// By position in the chat.
    Message(Identity, u64),
    /// By number, in the order of the outbox.
    Outgoing(Identity, u64),
    /// Of a picture, by the position of its message and its own number.
    Piece(Identity, u64, u8),
    /// What was said about a message, by its position.
    Notes(Identity, u64),
    /// The picture of a contact. It is kept like a piece (ADR-0054, ADR-0062).
    Portrait(Identity),
    /// Another device of the contact of this chat.
    Peer(Identity, Identity),
    /// By number, in the order of the outbox of another device of the contact.
    PeerOutgoing(Identity, Identity, u64),
    /// The numbered events with a contact's account, or with ours for `None` (ADR-0072).
    Chains(Option<Identity>),
    /// Where our mailboxes are while we move to another relay, and what devices told us about theirs.
    Moving,
}

impl Part {
    pub fn place(self) -> Place {
        let (chat, kind, name) = match self {
            Self::Profile => (None, 1, Writer::new()),
            Self::Keys => (None, 2, Writer::new()),
            Self::Account => (None, 8, Writer::new()),
            Self::Recovery => (None, 9, Writer::new()),
            Self::Contact(chat) => (Some(chat), 3, Writer::new()),
            Self::Session(chat) => (Some(chat), 4, Writer::new()),
            Self::Mailbox(chat, address) => (chat, 5, Writer::new().fixed(&address.0)),
            Self::Public(address) => (None, 10, Writer::new().fixed(&address.0)),
            Self::Search(address) => (None, 11, Writer::new().fixed(&address.0)),
            Self::Message(chat, position) => (Some(chat), 6, Writer::new().number(position)),
            Self::Outgoing(chat, number) => (Some(chat), 7, Writer::new().number(number)),
            Self::Notes(chat, position) => (Some(chat), 13, Writer::new().number(position)),
            Self::Piece(chat, position, number) => (
                Some(chat),
                PIECE,
                Writer::new().number(position).byte(number),
            ),
            Self::Portrait(chat) => (Some(chat), PIECE, Writer::new()),
            Self::Peer(chat, device) => (Some(chat), 14, Writer::new().fixed(&device.0)),
            Self::PeerOutgoing(chat, device, number) => (
                Some(chat),
                15,
                Writer::new().fixed(&device.0).number(number),
            ),
            Self::Chains(chat) => (chat, 16, Writer::new()),
            Self::Moving => (None, 17, Writer::new()),
        };
        let key = Writer::new().byte(kind).fixed(&name.finish()).finish();
        Place { chat, key }
    }

    /// Finds out what belongs in a place.
    pub fn at(place: &Place) -> Result<Self, FormatError> {
        let mut reader = Reader::new(&place.key);
        let part = match (reader.byte()?, place.chat) {
            (1, None) => Self::Profile,
            (2, None) => Self::Keys,
            (8, None) => Self::Account,
            (9, None) => Self::Recovery,
            (3, Some(chat)) => Self::Contact(chat),
            (4, Some(chat)) => Self::Session(chat),
            (5, chat) => Self::Mailbox(chat, Address(reader.fixed()?)),
            (10, None) => Self::Public(Address(reader.fixed()?)),
            (11, None) => Self::Search(Address(reader.fixed()?)),
            (6, Some(chat)) => Self::Message(chat, reader.number()?),
            (7, Some(chat)) => Self::Outgoing(chat, reader.number()?),
            (PIECE, Some(chat)) if reader.is_empty() => Self::Portrait(chat),
            (PIECE, Some(chat)) => Self::Piece(chat, reader.number()?, reader.byte()?),
            (13, Some(chat)) => Self::Notes(chat, reader.number()?),
            (14, Some(chat)) => Self::Peer(chat, Identity(reader.fixed()?)),
            (15, Some(chat)) => {
                Self::PeerOutgoing(chat, Identity(reader.fixed()?), reader.number()?)
            }
            (16, chat) => Self::Chains(chat),
            (17, None) => Self::Moving,
            _ => return Err(FormatError::Invalid),
        };
        reader.end()?;
        Ok(part)
    }

    /// Whether the store keeps its bytes until they are read (ADR-0054).
    pub const fn is_piece(self) -> bool {
        matches!(self, Self::Piece(..) | Self::Portrait(_))
    }

    pub const fn chat(self) -> Option<Identity> {
        match self {
            Self::Profile
            | Self::Keys
            | Self::Account
            | Self::Recovery
            | Self::Public(_)
            | Self::Search(_)
            | Self::Moving => None,
            Self::Mailbox(chat, _) | Self::Chains(chat) => chat,
            Self::Contact(chat)
            | Self::Session(chat)
            | Self::Message(chat, _)
            | Self::Outgoing(chat, _)
            | Self::Notes(chat, _)
            | Self::Piece(chat, ..)
            | Self::Portrait(chat)
            | Self::Peer(chat, _)
            | Self::PeerOutgoing(chat, ..) => Some(chat),
        }
    }
}

/// Starts a value. Every kind of record has the same version.
pub fn write() -> Writer {
    Writer::new().byte(VERSION)
}

pub fn read(value: &[u8]) -> Result<Reader<'_>, FormatError> {
    let mut reader = Reader::new(value);
    reader.version(VERSION)?;
    Ok(reader)
}

pub const fn mode_number(mode: Mode) -> u8 {
    match mode {
        Mode::Fast => 1,
        Mode::Private => 2,
    }
}

pub fn read_mode(reader: &mut Reader<'_>) -> Result<Mode, FormatError> {
    match reader.byte()? {
        1 => Ok(Mode::Fast),
        2 => Ok(Mode::Private),
        _ => Err(FormatError::Invalid),
    }
}

const STATES: [State; 5] = [
    State::Waiting,
    State::Sent,
    State::Delivered,
    State::Failed,
    State::Received,
];

pub fn state_number(state: State) -> u8 {
    let position = STATES.iter().position(|known| *known == state);
    position
        .and_then(|position| u8::try_from(position).ok())
        .unwrap_or(u8::MAX)
}

pub fn read_state(reader: &mut Reader<'_>) -> Result<State, FormatError> {
    let state = STATES.get(usize::from(reader.byte()?));
    state.copied().ok_or(FormatError::Invalid)
}
