// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Accounts and first messages too large for one event travel in parts. A reader joins them, and drops
//! everything as soon as one part contradicts another (as RFC 5722 does with overlapping fragments).

use crate::bytes::{FormatError, Reader, Writer};
use crate::devices::{CONTACT_ADDED, CONTACT_ADDED_AROUND};
use crate::event::{self, ACCOUNT, Body, EventId, HELLO};
use alkanet_crypto_core::sha256;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

pub const ACCOUNT_PART: u8 = 28;

/// The most parts of one whole.
pub const MAX_ACCOUNT_PARTS: u8 = 10;

/// The most bytes of one part, so that it fits one event that names the lists and its place in a chain.
pub const MAX_ACCOUNT_PART: usize = 65_376;

/// The longest hello or account, its kind included. More than the largest account that can be shown.
pub const MAX_JOINED: usize = 600_000;

/// The longest contact that another own device met, its kind included: the longest account, and what is around it.
pub const MAX_JOINED_CONTACT: usize = MAX_JOINED + CONTACT_ADDED_AROUND;

/// ID of the whole, hash of the whole, number of the part, number of parts.
const START: usize = 16 + 32 + 1 + 1;

/// One part of an account, a first message or a contact for own devices. The whole is its kind, 4, 5 or 22,
/// followed by its content.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountPart {
    /// The same for all parts of one whole, and no other event.
    pub of: EventId,
    /// SHA-256 of the whole.
    pub hash: [u8; 32],
    /// Counted from 0.
    pub part: u8,
    pub parts: u8,
    pub bytes: Vec<u8>,
}

/// The longest whole of this kind, its kind included, or `None` if it is never split.
const fn longest(kind: u8) -> Option<usize> {
    match kind {
        HELLO | ACCOUNT => Some(MAX_JOINED),
        CONTACT_ADDED => Some(MAX_JOINED_CONTACT),
        _ => None,
    }
}

fn check(part: &AccountPart) -> Result<(), FormatError> {
    if part.parts > MAX_ACCOUNT_PARTS || part.bytes.len() > MAX_ACCOUNT_PART {
        return Err(FormatError::TooLarge);
    }
    if part.parts < 2 || part.part >= part.parts || part.bytes.is_empty() {
        return Err(FormatError::Invalid);
    }
    Ok(())
}

pub fn write(part: &AccountPart) -> Result<(u8, Vec<u8>), FormatError> {
    check(part)?;
    let content = Writer::new().fixed(&part.of.0).fixed(&part.hash);
    let content = content.byte(part.part).byte(part.parts).fixed(&part.bytes);
    Ok((ACCOUNT_PART, content.finish()))
}

/// `None` if this is another kind of event. Kinds 16, 17 and 18 never accept it inside.
pub fn read(kind: u8, content: &[u8]) -> Result<Option<Body>, FormatError> {
    if kind != ACCOUNT_PART {
        return Ok(None);
    }
    let mut reader = Reader::new(content);
    let (of, hash) = (EventId(reader.fixed()?), reader.fixed()?);
    let (part, parts) = (reader.byte()?, reader.byte()?);
    let bytes = reader.take(content.len().saturating_sub(START))?.to_vec();
    reader.end()?;
    let part = AccountPart {
        of,
        hash,
        part,
        parts,
        bytes,
    };
    check(&part)?;
    Ok(Some(Body::AccountPart(part)))
}

/// The parts of a hello, an account or a contact for own devices, each with at most [`MAX_ACCOUNT_PART`] bytes,
/// and always at least two.
///
/// # Errors
/// If it is another kind of event, or longer than [`MAX_JOINED`], or [`MAX_JOINED_CONTACT`] for a contact.
pub fn split(whole: &Body, of: EventId) -> Result<Vec<AccountPart>, FormatError> {
    let (kind, content) = event::content(whole)?;
    let longest = longest(kind).ok_or(FormatError::Invalid)?;
    let whole = [&[kind][..], &content].concat();
    if whole.len() > longest {
        return Err(FormatError::TooLarge);
    }
    let count = whole.len().div_ceil(MAX_ACCOUNT_PART).max(2);
    let size = whole.len().div_ceil(count);
    let hash = sha256(&whole);
    let parts = u8::try_from(count).map_err(|_| FormatError::TooLarge)?;
    let pieces = whole.chunks(size).zip(0..);
    let split = pieces.map(|(bytes, part)| AccountPart {
        of,
        hash,
        part,
        parts,
        bytes: bytes.to_vec(),
    });
    Ok(split.collect())
}

/// One whole in progress. It holds only the parts that arrived, never what a part claims.
#[derive(Clone, Debug)]
pub struct Joining {
    of: EventId,
    hash: [u8; 32],
    pieces: Vec<Option<Vec<u8>>>,
    length: usize,
}

impl Joining {
    /// Waits for the whole to which this part belongs. Add the part itself with [`Joining::add`].
    #[must_use]
    pub fn new(part: &AccountPart) -> Self {
        Self {
            of: part.of,
            hash: part.hash,
            pieces: vec![None; usize::from(part.parts)],
            length: 0,
        }
    }

    #[must_use]
    pub const fn of(&self) -> EventId {
        self.of
    }

    /// The whole once the last part arrived, as if it had arrived in one event.
    ///
    /// # Errors
    /// If the part contradicts an earlier one, or the whole is too long, damaged or of another kind. Then the
    /// whole is dropped.
    pub fn add(&mut self, part: AccountPart) -> Result<Option<Body>, FormatError> {
        check(&part)?;
        let fits = (part.of, part.hash, usize::from(part.parts))
            == (self.of, self.hash, self.pieces.len());
        let slot = self.pieces.get_mut(usize::from(part.part));
        let Some(slot) = slot.filter(|_| fits) else {
            return Err(FormatError::Invalid);
        };
        match slot {
            Some(earlier) if *earlier == part.bytes => return Ok(None),
            Some(_) => return Err(FormatError::Invalid),
            None => {}
        }
        self.length += part.bytes.len();
        if self.length > MAX_JOINED_CONTACT {
            return Err(FormatError::TooLarge);
        }
        *slot = Some(part.bytes);
        if self.pieces.iter().any(Option::is_none) {
            return Ok(None);
        }
        self.whole().map(Some)
    }

    fn whole(&self) -> Result<Body, FormatError> {
        let whole: Vec<u8> = self.pieces.iter().flatten().flatten().copied().collect();
        if sha256(&whole) != self.hash {
            return Err(FormatError::Invalid);
        }
        let (kind, content) = whole.split_first().ok_or(FormatError::Invalid)?;
        let longest = longest(*kind).ok_or(FormatError::Invalid)?;
        if whole.len() > longest {
            return Err(FormatError::TooLarge);
        }
        event::decode_body(*kind, String::new(), content)
    }
}
