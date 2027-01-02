// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The state of a relay.

use crate::protocol::{Refusal, Request, Response, Secret};
use alkanet_envelope_core::{Address, Envelope};
use alloc::collections::{BTreeMap, VecDeque};
use alloc::vec::Vec;

/// In milliseconds.
const DAY: u64 = 24 * 3_600_000;

/// What a relay is willing to hold.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub mailboxes: usize,
    /// How many envelopes a mailbox takes in a day, also if they were fetched. If only waiting ones counted,
    /// whoever fills a mailbox could see when its owner was there.
    pub envelopes_per_day: usize,
    /// The longest time in milliseconds that an envelope is kept.
    pub keep_for: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            mailboxes: 10_000,
            envelopes_per_day: 1_000,
            keep_for: 14 * 24 * 3_600_000,
        }
    }
}

#[derive(Debug)]
struct Mailbox {
    secret: Secret,
    waiting: VecDeque<Waiting>,
    /// When envelopes were dropped off here in the last day.
    arrivals: VecDeque<u64>,
    card: Option<Card>,
}

/// What the owner of a public address shows to whoever looks.
#[derive(Debug)]
struct Card {
    delete_at: u64,
    content: Vec<u8>,
}

#[derive(Debug)]
struct Waiting {
    number: u64,
    delete_at: u64,
    envelope: Vec<u8>,
}

#[derive(Debug, Default)]
pub struct Mailboxes {
    limits: Limits,
    by_address: BTreeMap<Address, Mailbox>,
    dropped: u64,
}

impl Mailboxes {
    #[must_use]
    pub fn new(limits: Limits) -> Self {
        Self {
            limits,
            ..Self::default()
        }
    }

    /// Answers an encoded request. `now` is in milliseconds since 1970.
    pub fn answer(&mut self, request: &[u8], now: u64) -> Vec<u8> {
        let result = Request::decode(request)
            .map_err(|_| Refusal::Malformed)
            .and_then(|request| self.handle(request, now));
        result.unwrap_or_else(Response::Refused).encode()
    }

    fn handle(&mut self, request: Request, now: u64) -> Result<Response, Refusal> {
        match request {
            Request::Open { address, secret } => self.open(address, secret),
            Request::Drop { envelope } => self.drop_off(envelope, now),
            Request::Next {
                address,
                secret,
                done,
            } => {
                let mailbox = self.by_address.get_mut(&address);
                let mailbox = mailbox.filter(|mailbox| mailbox.secret == secret);
                Ok(mailbox.ok_or(Refusal::NoAccess)?.next(done, now))
            }
            Request::Show {
                address,
                secret,
                card,
            } => {
                let mailbox = self.by_address.get_mut(&address);
                let mailbox = mailbox.filter(|mailbox| mailbox.secret == secret);
                let delete_at = now.saturating_add(self.limits.keep_for);
                let content = card;
                let is_empty = content.is_empty();
                let card = Card { delete_at, content };
                mailbox.ok_or(Refusal::NoAccess)?.card = (!is_empty).then_some(card);
                Ok(Response::Done)
            }
            Request::Look { address } => {
                let mailbox = self.by_address.get(&address);
                let card = mailbox.and_then(|mailbox| mailbox.card.as_ref());
                let card = card.filter(|card| card.delete_at > now);
                let card = card.ok_or(Refusal::NoAccess)?.content.clone();
                Ok(Response::Card { card })
            }
            // The relay program hands calls to `Meetings`; they never reach a mailbox.
            Request::Meet { .. } => Err(Refusal::Malformed),
        }
    }

    fn open(&mut self, address: Address, secret: Secret) -> Result<Response, Refusal> {
        if let Some(mailbox) = self.by_address.get(&address) {
            let ours = mailbox.secret == secret;
            return if ours {
                Ok(Response::Done)
            } else {
                Err(Refusal::NoAccess)
            };
        }
        if self.by_address.len() >= self.limits.mailboxes {
            return Err(Refusal::Full);
        }
        self.by_address.insert(
            address,
            Mailbox {
                secret,
                waiting: VecDeque::new(),
                arrivals: VecDeque::new(),
                card: None,
            },
        );
        Ok(Response::Done)
    }

    fn drop_off(&mut self, envelope: Vec<u8>, now: u64) -> Result<Response, Refusal> {
        let decoded = Envelope::decode(&envelope).map_err(|_| Refusal::Malformed)?;
        if decoded.expires_at <= now {
            return Err(Refusal::Expired);
        }
        let mailbox = self
            .by_address
            .get_mut(&decoded.to)
            .ok_or(Refusal::NoAccess)?;
        mailbox.forget_expired(now);
        mailbox
            .arrivals
            .retain(|arrival| arrival.saturating_add(DAY) > now);
        if mailbox.arrivals.len() >= self.limits.envelopes_per_day {
            return Err(Refusal::Full);
        }
        // A repeated one counts as well. Otherwise the limit would tell whether the first was fetched.
        mailbox.arrivals.push_back(now);
        if mailbox
            .waiting
            .iter()
            .any(|waiting| waiting.envelope == envelope)
        {
            // The sender did not hear our answer and tries again.
            return Ok(Response::Done);
        }
        // Never used before, also not before a restart: a late request would delete the wrong envelope.
        self.dropped = now.max(self.dropped + 1);
        let delete_at = decoded
            .expires_at
            .min(now.saturating_add(self.limits.keep_for));
        mailbox.waiting.push_back(Waiting {
            number: self.dropped,
            delete_at,
            envelope,
        });
        Ok(Response::Done)
    }
}

impl Mailbox {
    fn next(&mut self, done: Option<u64>, now: u64) -> Response {
        self.forget_expired(now);
        self.waiting.retain(|waiting| Some(waiting.number) != done);
        self.waiting
            .front()
            .map_or(Response::Empty, |waiting| Response::Envelope {
                number: waiting.number,
                envelope: waiting.envelope.clone(),
            })
    }

    fn forget_expired(&mut self, now: u64) {
        self.waiting.retain(|waiting| waiting.delete_at > now);
    }
}
