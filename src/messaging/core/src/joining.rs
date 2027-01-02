// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Accounts and first messages too large for one event. They are sent in parts, and joined in memory only, with
//! limits, so that a contact or a stranger cannot fill it. See the threat "a contact fills memory or mixes accounts
//! with parts of a proof".

use crate::client::{Client, CommandError};
use crate::records::Part;
use alkanet_crypto_core::{Identity, Moment, Sessions};
use alkanet_envelope_core::{AccountPart, Body, EventId, Joining, split};
use alloc::vec::Vec;

/// Wholes in progress from people who are not contacts yet.
const MAX_FROM_STRANGERS: usize = 4;
/// Wholes in progress from everyone. Each holds at most [`alkanet_envelope_core::MAX_JOINED`] bytes.
const MAX_WHOLES: usize = 16;
/// How long a whole may wait for its other parts, in milliseconds.
const KEEP_FOR: u64 = 24 * 3_600_000;

struct Whole {
    from: Identity,
    stranger: bool,
    started_at: u64,
    joining: Joining,
}

/// The wholes in progress, the oldest first. At most one for each sender.
#[derive(Default)]
pub struct Joinings(Vec<Whole>, Vec<Identity>);

impl Joinings {
    /// The whole once its last part arrived. A part that does not fit drops its whole, and gives `None` as well.
    pub fn add(
        &mut self,
        (from, stranger): (Identity, bool),
        part: AccountPart,
        now: u64,
    ) -> Option<Body> {
        while let Some(index) = self
            .0
            .iter()
            .position(|whole| now.saturating_sub(whole.started_at) >= KEEP_FOR)
        {
            self.drop_at(index);
        }
        let earlier = self.0.iter().position(|whole| whole.from == from);
        let index = match earlier {
            Some(index) if self.0[index].joining.of() == part.of => index,
            _ => {
                // A newer whole replaces the older one.
                self.0.retain(|whole| whole.from != from);
                self.start((from, stranger), &part, now)
            }
        };
        let added = self.0[index].joining.add(part);
        match added {
            Ok(None) => None,
            Ok(Some(whole)) => {
                self.0.remove(index);
                Some(whole)
            }
            Err(_) => {
                self.drop_at(index);
                None
            }
        }
    }

    fn start(&mut self, (from, stranger): (Identity, bool), part: &AccountPart, now: u64) -> usize {
        let strangers = || self.0.iter().filter(|whole| whole.stranger).count();
        if stranger
            && strangers() >= MAX_FROM_STRANGERS
            && let Some(oldest) = self.0.iter().position(|whole| whole.stranger)
        {
            self.drop_at(oldest);
        }
        if self.0.len() >= MAX_WHOLES {
            self.drop_at(0);
        }
        self.0.push(Whole {
            from,
            stranger,
            started_at: now,
            joining: Joining::new(part),
        });
        self.0.len() - 1
    }

    fn drop_at(&mut self, index: usize) {
        let whole = self.0.remove(index);
        if whole.stranger {
            self.1.push(whole.from);
        }
    }

    /// Whether a part from this sender waits for the others.
    pub fn waits_for(&self, from: Identity) -> bool {
        self.0.iter().any(|whole| whole.from == from)
    }
}

impl<S: Sessions> Client<S> {
    /// How many accounts in parts wait for more parts. They are kept in memory only.
    #[must_use]
    pub fn joining(&self) -> usize {
        self.joinings.0.len()
    }

    /// Sends a hello or an account in one event, or in parts if it does not fit one.
    pub(crate) fn send_whole(
        &mut self,
        to: Identity,
        whole: &Body,
        moment: &mut Moment<'_>,
    ) -> Result<EventId, CommandError> {
        match self.send(to, whole.clone(), moment) {
            Err(CommandError::TooLong) => {}
            sent => return sent,
        }
        let of = EventId(moment.bytes());
        for part in split(whole, of)? {
            self.send_part(to, Some(of), Body::AccountPart(part), moment)?;
        }
        Ok(of)
    }

    /// Gives back any event that is not a part, and a whole once its last part arrived.
    pub(crate) fn joined(&mut self, from: Identity, body: Body, now: u64) -> Option<Body> {
        let Body::AccountPart(part) = body else {
            return Some(body);
        };
        let stranger = !self.contacts.contains_key(&from);
        let whole = self.joinings.add((from, stranger), part, now);
        self.forget_strangers();
        whole
    }

    /// Strangers whose parts were dropped keep no session: each could otherwise leave one behind.
    fn forget_strangers(&mut self) {
        for stranger in core::mem::take(&mut self.joinings.1) {
            if !self.contacts.contains_key(&stranger) && !self.joinings.waits_for(stranger) {
                self.sessions.forget(stranger);
                self.unsaved.mark(Part::Session(stranger));
            }
        }
    }
}
