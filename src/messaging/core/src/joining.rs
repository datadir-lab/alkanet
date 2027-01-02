// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Accounts, first messages and contacts for own devices too large for one event. They are sent in parts, and joined
//! in memory only, with limits, so that a contact or a stranger cannot fill it. See the threat "a contact fills memory
//! or mixes accounts with parts of a proof".

use crate::client::{Client, CommandError};
use crate::records::Part;
use alkanet_crypto_core::{Identity, Moment, Sessions};
use alkanet_envelope_core::{AccountPart, Between, Body, EventId, Joining, split};
use alloc::boxed::Box;
use alloc::vec::Vec;

/// Wholes in progress from people who are not contacts yet.
const MAX_FROM_STRANGERS: usize = 4;
/// Wholes in progress from everyone. Each holds at most [`alkanet_envelope_core::MAX_JOINED`] bytes.
const MAX_WHOLES: usize = 16;
/// How long a whole may wait for its other parts, in milliseconds.
const KEEP_FOR: u64 = 24 * 3_600_000;

/// Who sent a part.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Sender {
    /// One of our own listed devices. It tells us about every contact at once, so it may have several wholes.
    Own,
    Contact,
    /// Its session is forgotten when its whole is dropped.
    Stranger,
}

struct Whole {
    from: Identity,
    sender: Sender,
    started_at: u64,
    joining: Joining,
}

/// The wholes in progress, the oldest first. At most one for each contact or stranger.
#[derive(Default)]
pub struct Joinings(Vec<Whole>, Vec<Identity>);

impl Joinings {
    /// The whole once its last part arrived. A part that does not fit drops its whole, and gives `None` as well.
    pub fn add(
        &mut self,
        (from, sender): (Identity, Sender),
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
        let same = |whole: &Whole| whole.from == from && whole.joining.of() == part.of;
        let index = match self.0.iter().position(same) {
            Some(index) => index,
            None => {
                // From a contact or a stranger, a newer whole replaces the older one.
                if sender != Sender::Own {
                    self.0.retain(|whole| whole.from != from);
                }
                self.start((from, sender), &part, now)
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

    fn start(&mut self, (from, sender): (Identity, Sender), part: &AccountPart, now: u64) -> usize {
        let is_stranger = |whole: &Whole| whole.sender == Sender::Stranger;
        let strangers = || self.0.iter().filter(|whole| is_stranger(whole)).count();
        if sender == Sender::Stranger
            && strangers() >= MAX_FROM_STRANGERS
            && let Some(oldest) = self.0.iter().position(is_stranger)
        {
            self.drop_at(oldest);
        }
        if self.0.len() >= MAX_WHOLES {
            self.drop_at(0);
        }
        self.0.push(Whole {
            from,
            sender,
            started_at: now,
            joining: Joining::new(part),
        });
        self.0.len() - 1
    }

    fn drop_at(&mut self, index: usize) {
        let whole = self.0.remove(index);
        if whole.sender == Sender::Stranger {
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

    /// Sends a hello or an account to a contact in one event, or in parts if it does not fit one.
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

    /// Sends an event to one of our own devices in one event, or in parts if it does not fit one.
    pub(crate) fn send_between_whole(
        &mut self,
        device: Identity,
        between: Between,
        moment: &mut Moment<'_>,
    ) -> Result<EventId, CommandError> {
        let whole = Body::Between(Box::new(between));
        match self.send_to_device(device, None, whole.clone(), moment) {
            Err(CommandError::TooLong) => {}
            sent => return sent,
        }
        let of = EventId(moment.bytes());
        for part in split(&whole, of)? {
            self.send_to_device(device, Some(of), Body::AccountPart(part), moment)?;
        }
        Ok(of)
    }

    /// Gives back any event that is not a part, and a whole once its last part arrived.
    pub(crate) fn joined(&mut self, from: Identity, body: Body, now: u64) -> Option<Body> {
        let Body::AccountPart(part) = body else {
            return Some(body);
        };
        let sender = if self.own_listed().contains(&from) {
            Sender::Own
        } else if self.contacts.contains_key(&from) {
            Sender::Contact
        } else {
            Sender::Stranger
        };
        let whole = self.joinings.add((from, sender), part, now);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn part(of: u8, part: u8, byte: u8) -> AccountPart {
        AccountPart {
            of: EventId([of; 16]),
            hash: [0; 32],
            part,
            parts: 2,
            bytes: alloc::vec![byte; 10],
        }
    }

    /// Adds a part and then one that contradicts it, which drops the whole.
    fn dropped(joinings: &mut Joinings, from: (Identity, Sender)) {
        assert_eq!(joinings.add(from, part(1, 0, 5), 0), None);
        assert_eq!(joinings.add(from, part(1, 0, 6), 0), None);
        assert!(!joinings.waits_for(from.0));
    }

    #[test]
    fn a_dropped_whole_from_our_own_device_never_forgets_its_session() {
        let mut joinings = Joinings::default();
        dropped(&mut joinings, (Identity([1; 33]), Sender::Own));
        dropped(&mut joinings, (Identity([2; 33]), Sender::Contact));
        assert_eq!(joinings.1, [], "neither is forgotten");
        dropped(&mut joinings, (Identity([3; 33]), Sender::Stranger));
        assert_eq!(
            joinings.1,
            [Identity([3; 33])],
            "only the stranger is forgotten"
        );
    }

    #[test]
    fn our_own_device_keeps_several_wholes_within_the_total() {
        let mut joinings = Joinings::default();
        let own = (Identity([1; 33]), Sender::Own);
        for of in 0..20 {
            assert_eq!(joinings.add(own, part(of, 0, 5), 0), None);
        }
        assert_eq!(joinings.0.len(), MAX_WHOLES, "the oldest make room");
        let contact = (Identity([2; 33]), Sender::Contact);
        for of in 0..3 {
            assert_eq!(joinings.add(contact, part(of, 0, 5), 0), None);
        }
        let of_contact = joinings.0.iter().filter(|whole| whole.from == contact.0);
        assert_eq!(of_contact.count(), 1, "a contact keeps one");
        assert_eq!(joinings.0.len(), MAX_WHOLES);
    }
}
