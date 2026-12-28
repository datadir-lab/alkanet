// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Pictures. They travel inside the chat like everything else, in several events. See ADR-0040.

use crate::client::{Client, CommandError};
use crate::contact::{Contact, Message, State};
use crate::records::{self, Part};
use alkanet_crypto_core::{Identity, Moment, Sessions};
use alkanet_envelope_core::{Body, EventId, FormatError, MAX_PARTS, MAX_PIECE, Reader, Writer};
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

/// The largest picture in bytes.
pub const MAX_PICTURE: usize = MAX_PIECE * MAX_PARTS as usize;

/// A picture, or the pieces of it that arrived so far. Nobody has checked yet that it is one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    parts: u8,
    /// Shared, because screens copy messages all the time.
    pieces: BTreeMap<u8, Arc<[u8]>>,
}

impl Picture {
    const fn new(parts: u8) -> Self {
        Self {
            parts,
            pieces: BTreeMap::new(),
        }
    }

    /// A whole picture, cut into pieces. `None` if it is empty or larger than [`MAX_PICTURE`].
    #[must_use]
    pub fn whole(bytes: &[u8]) -> Option<Self> {
        let parts = u8::try_from(bytes.len().div_ceil(MAX_PIECE)).ok()?;
        let pieces = (0..parts).zip(bytes.chunks(MAX_PIECE).map(Arc::from));
        (1..=MAX_PARTS).contains(&parts).then(|| Self {
            parts,
            pieces: pieces.collect(),
        })
    }

    #[must_use]
    pub const fn parts(&self) -> u8 {
        self.parts
    }

    /// How many parts are here.
    #[must_use]
    pub fn arrived(&self) -> usize {
        self.pieces.len()
    }

    /// All of it, or `None` if something is missing.
    #[must_use]
    pub fn bytes(&self) -> Option<Vec<u8>> {
        let is_whole = self.arrived() == usize::from(self.parts);
        is_whole.then(|| {
            let pieces = self.pieces.values();
            pieces.flat_map(|piece| piece.iter().copied()).collect()
        })
    }

    pub(crate) fn numbers(&self) -> impl Iterator<Item = u8> {
        self.pieces.keys().copied()
    }

    pub(crate) fn write_piece(&self, number: u8) -> Option<Writer> {
        let piece = self.pieces.get(&number)?;
        Some(records::write().sized(piece))
    }

    /// Adds what was saved.
    pub(crate) fn add(&mut self, number: u8, piece: &[u8]) -> Result<(), FormatError> {
        if number >= self.parts {
            return Err(FormatError::Invalid);
        }
        self.pieces.insert(number, piece.into());
        Ok(())
    }

    /// The end of a message's record. Texts have none.
    pub(crate) fn write(picture: Option<&Self>, writer: Writer) -> Writer {
        match picture {
            Some(picture) => writer.byte(picture.parts),
            None => writer,
        }
    }

    pub(crate) fn read(value: &mut Reader<'_>) -> Result<Option<Self>, FormatError> {
        if value.is_empty() {
            return Ok(None);
        }
        Ok(Some(Self::new(value.byte()?)))
    }
}

/// A piece that arrived.
pub struct Piece {
    pub picture: EventId,
    pub part: u8,
    pub parts: u8,
    pub bytes: Vec<u8>,
    pub at: u64,
}

impl Piece {
    /// Returns any other event unchanged.
    pub fn read(body: Body, at: u64) -> Result<Self, Body> {
        match body {
            Body::Picture {
                picture,
                part,
                parts,
                bytes,
            } => Ok(Self {
                picture,
                part,
                parts,
                bytes,
                at,
            }),
            other => Err(other),
        }
    }
}

impl Contact {
    /// The position of a picture that we receive. A new one gets its place now, so that the person knows about it.
    /// `None` if the piece contradicts what is there.
    fn place_of(&mut self, piece: &Piece) -> Option<usize> {
        let mut messages = self.messages.iter();
        let Some(position) = messages.position(|message| message.id == piece.picture) else {
            self.append(Message {
                id: piece.picture,
                at: piece.at,
                text: String::new(),
                picture: Some(Picture::new(piece.parts)),
                state: State::Received,
            });
            return Some(self.messages.len() - 1);
        };
        let message = &self.messages[position];
        let picture = message.picture.as_ref()?;
        let fits = message.state == State::Received
            && picture.parts == piece.parts
            && !picture.pieces.contains_key(&piece.part);
        fits.then_some(position)
    }
}

impl<S: Sessions> Client<S> {
    /// Sends a picture. It has to be encoded again before, so that it says nothing about its origin.
    ///
    /// # Errors
    /// If it is empty or larger than [`MAX_PICTURE`], or for the reasons of [`Client::write`].
    pub fn send_picture(
        &mut self,
        to: Identity,
        picture: &[u8],
        mut moment: Moment<'_>,
    ) -> Result<EventId, CommandError> {
        self.check_open(to)?;
        let ours = Picture::whole(picture).ok_or(CommandError::TooLong)?;
        let id = EventId(moment.bytes());
        for (part, bytes) in &ours.pieces {
            let body = Body::Picture {
                picture: id,
                part: *part,
                parts: ours.parts,
                bytes: bytes.to_vec(),
            };
            self.send_part(to, Some(id), body, &mut moment)?;
        }
        self.send_receipts(to, &mut moment);
        let message = Message {
            id,
            at: moment.now,
            text: String::new(),
            picture: Some(ours),
            state: State::Waiting,
        };
        self.append(to, message)?;
        Ok(id)
    }

    pub(crate) fn piece_arrived(&mut self, from: Identity, piece: Piece, moment: &mut Moment<'_>) {
        let Some(contact) = self.contacts.get_mut(&from) else {
            return;
        };
        let Some(position) = contact.place_of(&piece) else {
            return self.unreadable(Some(from));
        };
        let Some(picture) = &mut contact.messages[position].picture else {
            return;
        };
        picture.pieces.insert(piece.part, piece.bytes.into());
        let is_whole = picture.arrived() == usize::from(picture.parts);
        let position = position as u64;
        self.unsaved.mark(Part::Message(from, position));
        self.unsaved.mark(Part::Piece(from, position, piece.part));
        if is_whole {
            self.arrived(from, piece.picture, moment);
        }
    }
}
