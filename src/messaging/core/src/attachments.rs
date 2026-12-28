// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Pictures and recordings. They travel inside the chat like everything else, in several events. See ADR-0040.

use crate::client::{Client, CommandError};
use crate::contact::{Contact, Message, State};
use crate::forwarding::Origin;
use crate::noted::Notes;
use crate::records::{self, Part};
use alkanet_crypto_core::{Identity, Moment, Sessions};
use alkanet_envelope_core::{
    Body, EventId, FormatError, MAX_PARTS, MAX_PIECE, Media, Reader, Writer,
};
use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

/// The largest picture or recording in bytes.
pub const MAX_ATTACHMENT: usize = MAX_PIECE * MAX_PARTS as usize;

/// Follows the number of parts in the record of a recording.
const VOICE: u8 = 1;

/// What is said about something that is sent.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Wrap {
    Nothing,
    Once,
    Forwarded,
}

/// A picture or a recording, or the pieces of it that arrived so far. Nobody has checked yet that it is one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attachment {
    media: Media,
    parts: u8,
    /// Shared, because screens copy messages all the time.
    pieces: BTreeMap<u8, Arc<[u8]>>,
}

impl Attachment {
    const fn new(media: Media, parts: u8) -> Self {
        Self {
            media,
            parts,
            pieces: BTreeMap::new(),
        }
    }

    /// All of it, cut into pieces. `None` if it is empty or larger than [`MAX_ATTACHMENT`].
    #[must_use]
    pub fn whole(media: Media, bytes: &[u8]) -> Option<Self> {
        let parts = u8::try_from(bytes.len().div_ceil(MAX_PIECE)).ok()?;
        let pieces = (0..parts).zip(bytes.chunks(MAX_PIECE).map(Arc::from));
        (1..=MAX_PARTS).contains(&parts).then(|| Self {
            media,
            parts,
            pieces: pieces.collect(),
        })
    }

    #[must_use]
    pub const fn media(&self) -> Media {
        self.media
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

    #[must_use]
    pub fn is_whole(&self) -> bool {
        self.arrived() == usize::from(self.parts)
    }

    /// All of it, or `None` if something is missing.
    #[must_use]
    pub fn bytes(&self) -> Option<Vec<u8>> {
        self.is_whole().then(|| {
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
    pub(crate) fn write(attachment: Option<&Self>, writer: Writer) -> Writer {
        match attachment {
            Some(Self { media, parts, .. }) => match media {
                // As it was before there were recordings.
                Media::Picture => writer.byte(*parts),
                Media::Voice => writer.byte(*parts).byte(VOICE),
            },
            None => writer,
        }
    }

    pub(crate) fn read(value: &mut Reader<'_>) -> Result<Option<Self>, FormatError> {
        if value.is_empty() {
            return Ok(None);
        }
        let parts = value.byte()?;
        let media = if value.is_empty() {
            Media::Picture
        } else if value.byte()? == VOICE {
            Media::Voice
        } else {
            return Err(FormatError::Invalid);
        };
        Ok(Some(Self::new(media, parts)))
    }
}

/// A piece that arrived.
pub struct Piece {
    pub media: Media,
    pub of: EventId,
    pub part: u8,
    pub parts: u8,
    pub bytes: Vec<u8>,
    pub at: u64,
}

impl Piece {
    /// Returns any other event unchanged.
    pub fn read(body: Body, at: u64) -> Result<Self, Body> {
        match body {
            Body::Piece {
                media,
                of,
                part,
                parts,
                bytes,
            } => Ok(Self {
                media,
                of,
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
    /// The position of what we receive. A new one gets its place now, so that the person knows about it.
    /// `None` if the piece contradicts what is there.
    fn place_of(&mut self, piece: &Piece) -> Option<usize> {
        let mut messages = self.messages.iter();
        let Some(position) = messages.position(|message| message.id == piece.of) else {
            self.append(Message {
                id: piece.of,
                at: piece.at,
                text: String::new(),
                attachment: Some(Attachment::new(piece.media, piece.parts)),
                notes: Notes::default(),
                state: State::Received,
            });
            return Some(self.messages.len() - 1);
        };
        let message = &self.messages[position];
        let attachment = message.attachment.as_ref()?;
        let fits = message.state == State::Received
            && attachment.media == piece.media
            && attachment.parts == piece.parts
            && !attachment.pieces.contains_key(&piece.part);
        fits.then_some(position)
    }
}

impl<S: Sessions> Client<S> {
    /// Sends a picture or a recording. It must not say anything about its origin any more.
    ///
    /// # Errors
    /// If it is empty or larger than [`MAX_ATTACHMENT`], or for the reasons of [`Client::write`].
    pub fn attach(
        &mut self,
        to: Identity,
        media: Media,
        bytes: &[u8],
        moment: Moment<'_>,
    ) -> Result<EventId, CommandError> {
        self.send_attachment(to, (media, bytes), Wrap::Nothing, moment)
    }

    pub(crate) fn send_attachment(
        &mut self,
        to: Identity,
        (media, bytes): (Media, &[u8]),
        wrap: Wrap,
        mut moment: Moment<'_>,
    ) -> Result<EventId, CommandError> {
        self.check_open(to)?;
        let ours = Attachment::whole(media, bytes).ok_or(CommandError::TooLong)?;
        let contact = self.contacts.get(&to);
        let contact = contact.ok_or(CommandError::UnknownContact)?;
        let (wishes, ends_at) = (contact.wishes, contact.end_of_ours(moment.now));
        let id = EventId(moment.bytes());
        for (part, bytes) in &ours.pieces {
            let body = Body::Piece {
                media,
                of: id,
                part: *part,
                parts: ours.parts,
                bytes: bytes.to_vec(),
            };
            let body = match wrap {
                Wrap::Nothing => body,
                Wrap::Once => Body::Once(Box::new(body)),
                Wrap::Forwarded => Body::Forwarded(Box::new(body)),
            };
            self.send_part(to, Some(id), wishes.shorten(body), &mut moment)?;
        }
        self.send_receipts(to, &mut moment);
        let is_once = wrap == Wrap::Once;
        let kept = if is_once {
            Attachment::new(media, ours.parts)
        } else {
            ours
        };
        let message = Message {
            id,
            at: moment.now,
            text: String::new(),
            attachment: Some(kept),
            notes: Notes {
                ends_at,
                is_once,
                origin: if wrap == Wrap::Forwarded {
                    Origin::Forwarded
                } else {
                    Origin::Written
                },
                ..Notes::default()
            },
            state: State::Waiting,
        };
        self.append(to, message)?;
        Ok(id)
    }

    pub(crate) fn piece_arrived(&mut self, from: Identity, piece: Piece, moment: &mut Moment<'_>) {
        let Some(contact) = self.contacts.get_mut(&from) else {
            return;
        };
        let mut messages = contact.messages.iter();
        if messages.any(|message| message.id == piece.of && message.notes.is_gone) {
            return;
        }
        let Some(position) = contact.place_of(&piece) else {
            return self.unreadable(Some(from));
        };
        let Some(attachment) = &mut contact.messages[position].attachment else {
            return;
        };
        attachment.pieces.insert(piece.part, piece.bytes.into());
        let is_whole = attachment.is_whole();
        let position = position as u64;
        self.unsaved.mark(Part::Message(from, position));
        self.unsaved.mark(Part::Piece(from, position, piece.part));
        if is_whole {
            self.arrived(from, piece.of, moment);
        }
    }
}
