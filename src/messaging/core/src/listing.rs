// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The keys and the card of a public address, and how long they are kept. See ADR-0038.

use crate::mailbox::Mailbox;
use alkanet_envelope_core::{FormatError, Known, Reader, Writer};
use alkanet_relays_core::Request as RelayRequest;
use alloc::vec::Vec;

/// In milliseconds.
const DAY: u64 = 24 * 3_600_000;
/// How long strangers get the same keys.
const REPLACED_AFTER: u64 = 7 * DAY;
/// How long we still open requests with older keys, once nothing is left in the mailbox.
const KEPT_FOR: u64 = 2 * DAY;
/// Relays keep nothing longer than this.
const KEPT_AT_MOST: u64 = 14 * DAY;
/// Keys that strangers can use, and since when.
#[derive(Debug)]
pub struct Published {
    pub keys: Vec<u8>,
    pub made_at: u64,
}

/// What belongs to the mailbox of a public address.
#[derive(Debug, Default)]
pub struct Listing {
    /// The latest are last. Without any, the address was given up, and the relay has to take down the card.
    pub published: Vec<Published>,
    /// The signed card with the latest keys, until the relay has it.
    pub card: Option<Vec<u8>>,
    /// Whether the relay has the latest card.
    pub shown: bool,
    /// Whether the relay does not take cards.
    pub refused: bool,
    /// The state of our account whose card was too large for a relay. Not saved: after a restart, one signature
    /// finds it again.
    pub too_large: Option<Known>,
}

impl Listing {
    pub fn is_given_up(&self) -> bool {
        self.published.is_empty()
    }

    /// What the relay has to show, or `None` if it does already.
    pub fn next_card(&self) -> Option<Vec<u8>> {
        if self.is_given_up() {
            return Some(Vec::new());
        }
        self.card.clone().filter(|_| !self.shown)
    }

    /// Whether a card has to be signed for the relay, while our account is in the state `own`. A card that did not
    /// fit is signed again only once the account changed.
    pub fn needs_card(&self, own: Known) -> bool {
        let known_too_large = self.too_large == Some(own);
        self.card.is_none() && !self.shown && !self.is_given_up() && !known_too_large
    }

    pub fn is_due(&self, now: u64) -> bool {
        let latest = self.published.last();
        // Also if the clock was wrong, and is set back.
        latest.is_some_and(|latest| latest.made_at.abs_diff(now) >= REPLACED_AFTER)
    }

    /// When the latest keys have to be replaced, for a clock that does not go back.
    pub fn renewed_at(&self) -> Option<u64> {
        let latest = self.published.last()?;
        Some(latest.made_at.saturating_add(REPLACED_AFTER))
    }

    /// When [`Listing::take_old`] takes out keys next, for a mailbox that is not known to be empty.
    pub fn old_at(&self) -> Option<u64> {
        let replaced = self.published.get(1)?;
        Some(replaced.made_at.saturating_add(KEPT_AT_MOST))
    }

    /// Takes out the keys that nobody can need any more.
    pub fn take_old(&mut self, now: u64, is_empty: bool) -> Vec<Vec<u8>> {
        let kept_for = if is_empty { KEPT_FOR } else { KEPT_AT_MOST };
        let since = self.published.iter().skip(1).map(|next| next.made_at);
        let is_old = |replaced_at: u64| replaced_at.abs_diff(now) >= kept_for;
        let count = since.take_while(|at| is_old(*at)).count();
        let old = self.published.drain(..count);
        old.map(|published| published.keys).collect()
    }

    pub fn write(&self, writer: Writer) -> Writer {
        let published = self.published.iter();
        published.fold(writer, |writer, one| {
            writer.sized(&one.keys).number(one.made_at)
        })
    }

    pub fn read(value: &mut Reader<'_>) -> Result<Self, FormatError> {
        let mut listing = Self::default();
        while !value.is_empty() {
            listing.published.push(Published {
                keys: value.sized()?.to_vec(),
                made_at: value.number()?,
            });
        }
        Ok(listing)
    }
}

/// Puts up the card, or takes it down if it is empty.
pub fn show_card(mailbox: &Mailbox, card: Vec<u8>) -> Vec<u8> {
    let (address, secret) = (mailbox.address, mailbox.secret);
    let request = RelayRequest::Show {
        address,
        secret,
        card,
    };
    request.encode()
}
