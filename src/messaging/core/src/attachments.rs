// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Pictures and recordings. They travel inside the chat like everything else, in several events. See ADR-0040.

use crate::client::{Client, CommandError};
use crate::contact::{Contact, Message, State};
use crate::forwarding::Origin;
use crate::noted::Notes;
use crate::records::Part;
use alkanet_crypto_core::{Identity, Moment, Sessions};
use alkanet_envelope_core::{
    Body, EventId, FormatError, MAX_PARTS, MAX_PIECE, Media, Reader, Writer,
};
use alloc::boxed::Box;
use alloc::collections::BTreeSet;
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

impl Wrap {
    fn around(self, body: Body) -> Body {
        match self {
            Self::Nothing => body,
            Self::Once => Body::Once(Box::new(body)),
            Self::Forwarded => Body::Forwarded(Box::new(body)),
        }
    }

    fn origin(self) -> Origin {
        match self {
            Self::Forwarded => Origin::Forwarded,
            Self::Nothing | Self::Once => Origin::Written,
        }
    }
}

/// What describes a picture or a recording: its kind, and which of its pieces arrived. Their bytes are in the
/// store, and [`Client::reading`] finds them. Nobody has checked yet that it is one. See ADR-0054.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attachment {
    media: Media,
    parts: u8,
    arrived: BTreeSet<u8>,
}

impl Attachment {
    pub(crate) const fn new(media: Media, parts: u8) -> Self {
        Self {
            media,
            parts,
            arrived: BTreeSet::new(),
        }
    }

    /// What describes these bytes, all of which are here. `None` if they are empty or larger than
    /// [`MAX_ATTACHMENT`].
    #[must_use]
    pub fn whole(media: Media, bytes: &[u8]) -> Option<Self> {
        let parts = u8::try_from(bytes.len().div_ceil(MAX_PIECE)).ok()?;
        (1..=MAX_PARTS).contains(&parts).then(|| Self {
            media,
            parts,
            arrived: (0..parts).collect(),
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
        self.arrived.len()
    }

    #[must_use]
    pub fn is_whole(&self) -> bool {
        self.arrived() == usize::from(self.parts)
    }

    pub(crate) fn numbers(&self) -> impl Iterator<Item = u8> {
        self.arrived.iter().copied()
    }

    pub(crate) fn has(&self, number: u8) -> bool {
        self.arrived.contains(&number)
    }

    /// Notes a piece that was saved.
    pub(crate) fn add(&mut self, number: u8) -> Result<(), FormatError> {
        if number >= self.parts {
            return Err(FormatError::Invalid);
        }
        self.arrived.insert(number);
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
            && !attachment.has(piece.part);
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
        let pieces: Vec<Arc<[u8]>> = bytes.chunks(MAX_PIECE).map(Arc::from).collect();
        for (part, bytes) in (0..).zip(&pieces) {
            let body = Body::Piece {
                media,
                of: id,
                part,
                parts: ours.parts,
                bytes: bytes.to_vec(),
            };
            let body = wrap.around(body);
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
                origin: wrap.origin(),
                ..Notes::default()
            },
            state: State::Waiting,
        };
        let position = self.append(to, message)?;
        if !is_once {
            for (part, bytes) in (0..).zip(pieces) {
                self.unsaved.keep(Part::Piece(to, position, part), bytes);
            }
        }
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
        attachment.arrived.insert(piece.part);
        let is_whole = attachment.is_whole();
        let position = position as u64;
        self.unsaved.mark(Part::Message(from, position));
        let part = Part::Piece(from, position, piece.part);
        self.unsaved.keep(part, piece.bytes.into());
        if is_whole {
            self.arrived(from, piece.of, moment);
        }
    }
}
