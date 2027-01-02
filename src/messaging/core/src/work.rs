// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Requests to relays: which are due. See `answers.rs` for what comes back.

use crate::client::Client;
use crate::devices::Lane;
use crate::listing::show_card;
use crate::mailbox::Mailbox;
use crate::who::Standing;
use alkanet_crypto_core::{AnswerKey, Identity, Moment, RelayKey, Sessions};
use alkanet_envelope_core::{Address, EventId};
use alkanet_relays_core::{Request as RelayRequest, Response};
use alkanet_routes_core::{Mode, address, key};
use alloc::string::String;
use alloc::vec::Vec;

/// Times in milliseconds.
const GIVE_UP_AFTER: u64 = 20_000;
/// Tor may have to find the relay first.
const GIVE_UP_AFTER_TOR: u64 = 150_000;

/// Something the app has to send to a relay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    /// Pass this to [`Client::answer`].
    pub id: u64,
    /// The relay, as host and port, for this route.
    pub relay: String,
    /// The route to use. The app must not use any other.
    pub mode: Mode,
    /// Requests with different lanes must not share a path through Tor. The relay could otherwise tell that
    /// they come from one person.
    pub lane: Address,
    /// Encrypted for the relay.
    pub bytes: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    /// Create the mailbox, or fetch from it.
    Mailbox(Address),
    /// Show who we are at our public address.
    Card(Address),
    /// Stop showing it, because the address was given up.
    TakeDown(Address),
    /// Find out who is at the public address of someone else.
    Search(Address),
    /// Drop off a message for a contact.
    Message(Identity, EventId),
}

#[derive(Clone, Debug)]
pub struct Running {
    job: Job,
    mode: Mode,
    answer: AnswerKey,
    until: u64,
}

/// A request before it has a number.
pub(crate) struct Due {
    job: Job,
    mode: Mode,
    relay: String,
    key: RelayKey,
    lane: Address,
    bytes: Vec<u8>,
}

/// The routes that lead to this relay.
fn leading_to(relay: &str, routes: &[Mode]) -> Vec<Mode> {
    let routes = routes.iter().copied();
    routes
        .filter(|route| address(relay, *route).is_some())
        .collect()
}

impl<S: Sessions> Client<S> {
    /// The requests to send now, given the routes that work. Call it regularly and after every command.
    ///
    /// Whatever this does at a certain time has to be covered by [`Client::next_due`] too (`waking.rs`).
    pub fn due(&mut self, mut moment: Moment<'_>, routes: &[Mode]) -> Vec<Request> {
        self.erase_ended(moment.now);
        let sessions = self.unsaved.sessions();
        self.send_due_receipts(&mut moment);
        self.renew_keys(&mut moment);
        self.announce_moves(&mut moment);
        self.meet_devices(&mut moment);
        self.share_chats(&mut moment);
        if self.unsaved.sessions() > sessions {
            // Something was sealed just now. It leaves once it is saved: after a crash, the session would seal
            // other bytes with the same message key, which looks like a copy of this device (ADR-0072).
            return Vec::new();
        }
        let Moment { now, random } = moment;
        self.running.retain(|_, running| running.until > now);
        let found = self.planned(routes, &mut |at| at <= now);
        let mut requests = Vec::new();
        for due in found {
            let Due {
                job,
                mode,
                relay,
                key,
                lane,
                bytes,
            } = due;
            let sealed = self.sessions.seal_request(key, &bytes, random);
            // The relay's address has a key that is none. The message waits.
            let Ok((bytes, answer)) = sealed else {
                continue;
            };
            self.requests += 1;
            let until = now
                + match mode {
                    Mode::Fast => GIVE_UP_AFTER,
                    Mode::Private => GIVE_UP_AFTER_TOR,
                };
            let running = Running {
                job,
                mode,
                answer,
                until,
            };
            self.running.insert(self.requests, running);
            requests.push(Request {
                id: self.requests,
                relay,
                mode,
                lane,
                bytes,
            });
        }
        requests
    }

    /// Handles the answer to a request, or `None` if there was none. Answers may come late or twice.
    pub fn answer(&mut self, id: u64, answer: Option<&[u8]>, moment: Moment<'_>) {
        let Some(running) = self.running.remove(&id) else {
            return;
        };
        let response = answer.and_then(|sealed| {
            let opened = self.sessions.open_answer(&running.answer, sealed);
            Response::decode(&opened.ok()?).ok()
        });
        match running.job {
            Job::Mailbox(address) => {
                self.mailbox_answered((address, running.mode), response, moment);
            }
            Job::Card(address) => self.card_answered(address, response.as_ref(), moment.now),
            Job::TakeDown(address) => {
                self.take_down_answered(address, response.as_ref(), moment.now);
            }
            Job::Search(address) => self.search_answered(address, response, moment),
            Job::Message(to, id) => self.message_answered(to, id, response.as_ref(), moment.now),
        }
    }

    /// The requests that the routes allow. `take` gets the moment from which each one is due, and says whether to
    /// make it.
    pub(crate) fn planned(&self, routes: &[Mode], take: &mut impl FnMut(u64) -> bool) -> Vec<Due> {
        let mut found = self.due_mailboxes(routes, take);
        found.extend(self.due_messages(routes, take));
        found.extend(self.due_searches(routes, take));
        found
    }

    /// When the first running request is given up, so that it can be sent again.
    pub(crate) fn first_give_up(&self) -> Option<u64> {
        let running = self.running.values();
        running.map(|running| running.until).min()
    }

    fn is_running(&self, job: Job) -> bool {
        self.running.values().any(|running| running.job == job)
    }

    fn due_mailboxes(&self, routes: &[Mode], take: &mut impl FnMut(u64) -> bool) -> Vec<Due> {
        let mut due = Vec::new();
        let all = routes;
        for mailbox in &self.mailboxes {
            // Each at its own relay, which is an old one while we move (`moving.rs`).
            let relay = &mailbox.relay;
            let routes = leading_to(relay, all);
            let contact = mailbox.owner.and_then(|owner| self.contacts.get(&owner));
            // Whoever we have not agreed to cannot send us more, nor see from the relay whether we are there.
            if mailbox.is_spoiled() || contact.is_some_and(|contact| contact.request.is_some()) {
                continue;
            }
            let needed = contact.map_or(self.mode, |contact| contact.mode);
            let is_running =
                [Job::Mailbox, Job::Card, Job::TakeDown].map(|job| job(mailbox.address));
            let is_running = is_running.into_iter().any(|job| self.is_running(job));
            let Some((job, bytes)) = self.next_step(mailbox).filter(|_| !is_running) else {
                continue;
            };
            if let Some(mode) = needed.choose(&routes)
                && take(mailbox.next_look)
                && let (Some(host), Some(key)) = (address(relay, mode), key(relay))
            {
                due.push(Due {
                    job,
                    mode,
                    relay: host.into(),
                    key: RelayKey(key),
                    lane: mailbox.address,
                    bytes,
                });
            }
        }
        due
    }

    /// What to ask the relay about a mailbox, if anything.
    fn next_step(&self, mailbox: &Mailbox) -> Option<(Job, Vec<u8>)> {
        let look = (Job::Mailbox(mailbox.address), mailbox.request());
        let Some(listing) = &mailbox.listing else {
            return Some(look);
        };
        if !mailbox.open && !listing.is_given_up() {
            return Some(look);
        }
        if let Some(card) = listing.next_card() {
            let job = if card.is_empty() {
                Job::TakeDown
            } else {
                Job::Card
            };
            return Some((job(mailbox.address), show_card(mailbox, card)));
        }
        (!self.has_enough_requests()).then_some(look)
    }

    fn due_searches(&self, routes: &[Mode], take: &mut impl FnMut(u64) -> bool) -> Vec<Due> {
        let mut due = Vec::new();
        for search in &self.searches {
            let (relay, target) = (&search.public.relay, search.public.address);
            let job = Job::Search(target);
            if !self.is_running(job)
                && let Some(mode) = self.mode.choose(&leading_to(relay, routes))
                && take(search.next_try)
                && let (Some(host), Some(key)) = (address(relay, mode), key(relay))
            {
                due.push(Due {
                    job,
                    mode,
                    relay: host.into(),
                    key: RelayKey(key),
                    lane: target,
                    bytes: RelayRequest::Look { address: target }.encode(),
                });
            }
        }
        due
    }

    fn due_messages(&self, routes: &[Mode], take: &mut impl FnMut(u64) -> bool) -> Vec<Due> {
        let mut due = Vec::new();
        let own = self.own_devices.iter().map(|(device, peer)| Lane {
            device: *device,
            destination: peer.destination.as_ref(),
            outbox: &peer.outbox,
            next_try: peer.next_try,
        });
        let open = self.contacts.iter();
        let open = open.filter(|(chat, contact)| contact.standing(**chat) != Standing::Blocked);
        let lanes = open.flat_map(|(chat, contact)| contact.lanes(*chat));
        for lane in own.chain(lanes) {
            let Some(destination) = lane.destination else {
                continue;
            };
            let relay = &destination.relay;
            let routes = leading_to(relay, routes);
            let Some((message, mode)) = lane.outbox.next_allowed(&routes) else {
                continue;
            };
            let job = Job::Message(lane.device, message.id);
            if !self.is_running(job)
                && take(lane.next_try)
                && let (Some(host), Some(key)) = (address(relay, mode), key(relay))
            {
                let envelope = message.envelope.clone();
                due.push(Due {
                    job,
                    mode,
                    relay: host.into(),
                    key: RelayKey(key),
                    lane: destination.address,
                    bytes: RelayRequest::Drop { envelope }.encode(),
                });
            }
        }
        due
    }
}
