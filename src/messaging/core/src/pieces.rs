// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The bytes of pictures and recordings stay in the store until they are shown, played, forwarded or opened.
//! Reading them is up to the app, because this crate does no I/O. See ADR-0054.

use crate::client::Client;
use crate::records::{self, NotSaved, Part, Place, Store};
use crate::restoring::Damaged;
use alkanet_crypto_core::{Identity, Sessions};
use alkanet_envelope_core::{EventId, Media};
use alloc::sync::Arc;
use alloc::vec::Vec;

/// Where the pieces of a picture or a recording are. Those that are not saved yet come along.
#[derive(Clone, Debug)]
pub struct Reading {
    media: Media,
    pieces: Vec<(Place, Option<Arc<[u8]>>)>,
}

impl Reading {
    pub(crate) const fn new(media: Media, pieces: Vec<(Place, Option<Arc<[u8]>>)>) -> Self {
        Self { media, pieces }
    }

    #[must_use]
    pub const fn media(&self) -> Media {
        self.media
    }

    /// The places that [`Reading::join`] reads in the store, in order.
    pub fn places(&self) -> impl Iterator<Item = &Place> {
        self.pieces.iter().map(|(place, _)| place)
    }

    /// All of it. `None` if a piece is missing or damaged, or the store cannot read it now, for example
    /// because the chat was forgotten or the app is locked.
    ///
    /// # Errors
    /// If the store could not be read.
    pub fn join(&self, store: &mut (impl Store + ?Sized)) -> Result<Option<Vec<u8>>, NotSaved> {
        let mut bytes = Vec::new();
        for (place, unsaved) in &self.pieces {
            if let Some(piece) = unsaved {
                bytes.extend_from_slice(piece);
                continue;
            }
            let value = store.read(place)?;
            let Some(piece) = value.as_deref().and_then(piece_of) else {
                return Ok(None);
            };
            bytes.extend_from_slice(piece);
        }
        Ok(Some(bytes))
    }
}

/// The bytes in the record of a piece.
fn piece_of(value: &[u8]) -> Option<&[u8]> {
    let mut reader = records::read(value).ok()?;
    let piece = reader.sized().ok()?;
    reader.end().ok()?;
    Some(piece)
}

impl<S: Sessions> Client<S> {
    /// Notes a piece that was saved. Its bytes stay in the store.
    pub(crate) fn add_piece(&mut self, chat: Identity, at: u64, number: u8) -> Result<(), Damaged> {
        let position = usize::try_from(at).map_err(|_| Damaged)?;
        let message = self.known(chat)?.messages.get_mut(position);
        let picture = message.and_then(|message| message.attachment.as_mut());
        Ok(picture.ok_or(Damaged)?.add(number)?)
    }

    /// Where to read a picture or a recording. `None` if there is none, or a piece did not arrive yet.
    #[must_use]
    pub fn reading(&self, with: Identity, of: EventId) -> Option<Reading> {
        let contact = self.contacts.get(&with)?;
        let mut messages = contact.messages.iter();
        let position = messages.position(|message| message.id == of)?;
        let attachment = contact.messages[position].attachment.as_ref()?;
        if !attachment.is_whole() {
            return None;
        }
        let position = u64::try_from(position).ok()?;
        let pieces = (0..attachment.parts()).map(|number| {
            let part = Part::Piece(with, position, number);
            (part.place(), self.unsaved.piece(part).cloned())
        });
        Some(Reading {
            media: attachment.media(),
            pieces: pieces.collect(),
        })
    }
}
