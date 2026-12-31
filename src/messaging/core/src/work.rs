// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Requests to relays: which are due. See `answers.rs` for what comes back.

use crate::client::Client;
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
    /// Show who we are at our public address, or stop it.
    Card(Address),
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
struct Due {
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
    pub fn due(&mut self, mut moment: Moment<'_>, routes: &[Mode]) -> Vec<Request> {
        self.erase_ended(moment.now);
        self.send_due_receipts(&mut moment);
        self.renew_keys(&mut moment);
        let Moment { now, random } = moment;
        self.running.retain(|_, running| running.until > now);
        let mut found = self.due_mailboxes(now, routes);
        found.extend(self.due_messages(now, routes));
        found.extend(self.due_searches(now, routes));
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
            Job::Search(address) => self.search_answered(address, response, moment),
            Job::Message(to, id) => self.message_answered(to, id, response.as_ref(), moment.now),
        }
    }

    fn is_running(&self, job: Job) -> bool {
        self.running.values().any(|running| running.job == job)
    }

    fn due_mailboxes(&self, now: u64, routes: &[Mode]) -> Vec<Due> {
        let mut due = Vec::new();
        let relay = &self.profile.relay;
        // Most of the time nothing is due. Then neither the relay's address is read nor a request written.
        if self.mailboxes.iter().all(|mailbox| mailbox.next_look > now) {
            return due;
        }
        let routes = leading_to(relay, routes);
        for mailbox in &self.mailboxes {
            if mailbox.next_look > now {
                continue;
            }
            let contact = mailbox.owner.and_then(|owner| self.contacts.get(&owner));
            // Whoever we have not agreed to cannot send us more, nor see from the relay whether we are there.
            if mailbox.is_spoiled() || contact.is_some_and(|contact| contact.request.is_some()) {
                continue;
            }
            let needed = contact.map_or(self.mode, |contact| contact.mode);
            let Some(mode) = needed.choose(&routes) else {
                continue;
            };
            let is_running = [Job::Mailbox, Job::Card].map(|job| job(mailbox.address));
            let is_running = is_running.into_iter().any(|job| self.is_running(job));
            let Some((job, bytes)) = self.next_step(mailbox).filter(|_| !is_running) else {
                continue;
            };
            if let (Some(host), Some(key)) = (address(relay, mode), key(relay)) {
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
            return Some((Job::Card(mailbox.address), show_card(mailbox, card)));
        }
        (!self.has_enough_requests()).then_some(look)
    }

    fn due_searches(&self, now: u64, routes: &[Mode]) -> Vec<Due> {
        let mut due = Vec::new();
        for search in &self.searches {
            let (relay, target) = (&search.public.relay, search.public.address);
            let job = Job::Search(target);
            if search.next_try <= now
                && !self.is_running(job)
                && let Some(mode) = self.mode.choose(&leading_to(relay, routes))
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

    fn due_messages(&self, now: u64, routes: &[Mode]) -> Vec<Due> {
        let mut due = Vec::new();
        for (identity, contact) in &self.contacts {
            // Checked first: most of the time there is nothing to send, and the relay's address need not be read.
            let is_waiting = contact.next_try > now || contact.outbox.iter().next().is_none();
            if is_waiting || contact.standing(*identity) == Standing::Blocked {
                continue;
            }
            let relay = &contact.destination.relay;
            let routes = leading_to(relay, routes);
            if let Some((message, mode)) = contact.outbox.next_allowed(&routes)
                && let (Some(host), Some(key)) = (address(relay, mode), key(relay))
            {
                let job = Job::Message(*identity, message.id);
                if contact.next_try <= now && !self.is_running(job) {
                    let envelope = message.envelope.clone();
                    due.push(Due {
                        job,
                        mode,
                        relay: host.into(),
                        key: RelayKey(key),
                        lane: contact.destination.address,
                        bytes: RelayRequest::Drop { envelope }.encode(),
                    });
                }
            }
        }
        due
    }
}
