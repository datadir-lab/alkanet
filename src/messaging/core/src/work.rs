// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Requests to relays: which are due, and what their answers mean.

use crate::client::Client;
use crate::contact::State;
use crate::records::Part;
use crate::who::Standing;
use alkanet_crypto_core::{AnswerKey, Identity, Moment, RelayKey, Sessions};
use alkanet_envelope_core::{Address, EventId};
use alkanet_relays_core::{Refusal, Request as RelayRequest, Response};
use alkanet_routes_core::{Mode, address, key};
use alloc::string::String;
use alloc::vec::Vec;

/// Times in milliseconds.
const GIVE_UP_AFTER: u64 = 20_000;
/// Tor may have to find the relay first.
const GIVE_UP_AFTER_TOR: u64 = 150_000;
const RETRY_AFTER: u64 = 5_000;
const LOOK_AGAIN_AFTER: u64 = 2_000;
/// Up to twice as long, by chance. Looking everywhere at the same moments would show the relay which
/// mailboxes belong together.
const LOOK_AGAIN_AFTER_TOR: u64 = 8_000;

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
        self.send_due_receipts(&mut moment);
        let Moment { now, random } = moment;
        self.running.retain(|_, running| running.until > now);
        let mut found = self.due_mailboxes(now, routes);
        found.extend(self.due_messages(now, routes));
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
            Job::Message(to, id) => self.message_answered(to, id, response.as_ref(), moment.now),
        }
    }

    fn is_running(&self, job: Job) -> bool {
        self.running.values().any(|running| running.job == job)
    }

    fn due_mailboxes(&self, now: u64, routes: &[Mode]) -> Vec<Due> {
        let mut due = Vec::new();
        let relay = &self.profile.relay;
        let routes = leading_to(relay, routes);
        for mailbox in &self.mailboxes {
            let contact = mailbox.owner.and_then(|owner| self.contacts.get(&owner));
            // Whoever we have not agreed to cannot send us more, nor see from the relay whether we are there.
            if mailbox.is_spoiled() || contact.is_some_and(|contact| contact.request.is_some()) {
                continue;
            }
            let needed = contact.map_or(self.mode, |contact| contact.mode);
            let job = Job::Mailbox(mailbox.address);
            if mailbox.next_look <= now
                && !self.is_running(job)
                && let Some(mode) = needed.choose(&routes)
                && let (Some(host), Some(key)) = (address(relay, mode), key(relay))
            {
                due.push(Due {
                    job,
                    mode,
                    relay: host.into(),
                    key: RelayKey(key),
                    lane: mailbox.address,
                    bytes: mailbox.request(),
                });
            }
        }
        due
    }

    fn due_messages(&self, now: u64, routes: &[Mode]) -> Vec<Due> {
        let mut due = Vec::new();
        for (identity, contact) in &self.contacts {
            if contact.standing(*identity) == Standing::Blocked {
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

    fn mailbox_answered(
        &mut self,
        (address, mode): (Address, Mode),
        response: Option<Response>,
        mut moment: Moment<'_>,
    ) {
        let now = moment.now;
        let Some(mailbox) = self
            .mailboxes
            .iter_mut()
            .find(|known| known.address == address)
        else {
            return;
        };
        match response {
            Some(Response::Done) => mailbox.open = true,
            Some(Response::Empty) if mailbox.has_ended(now) => {
                // It exists, because we just looked into it.
                let _ = self.withdraw(address);
            }
            Some(Response::Empty) => {
                mailbox.next_look = now
                    + match mode {
                        Mode::Fast => LOOK_AGAIN_AFTER,
                        Mode::Private => {
                            let luck = u64::from(u16::from_be_bytes(moment.bytes()));
                            LOOK_AGAIN_AFTER_TOR + luck * LOOK_AGAIN_AFTER_TOR / u64::from(u16::MAX)
                        }
                    };
            }
            Some(Response::Envelope { number, envelope }) => {
                mailbox.done = Some(number);
                self.receive(address, &envelope, moment);
            }
            Some(Response::Refused(Refusal::NoAccess)) => {
                // The relay lost the mailbox, for example in a restart.
                mailbox.open = false;
                mailbox.done = None;
                mailbox.next_look = now + RETRY_AFTER;
            }
            Some(Response::Refused(_)) | None => mailbox.next_look = now + RETRY_AFTER,
        }
    }

    fn message_answered(
        &mut self,
        to: Identity,
        id: EventId,
        response: Option<&Response>,
        now: u64,
    ) {
        let Some(contact) = self.contacts.get_mut(&to) else {
            return;
        };
        let state = match response {
            Some(Response::Done) => State::Sent,
            Some(Response::Refused(Refusal::Expired | Refusal::Malformed)) => State::Failed,
            // Also when the mailbox is missing: its owner may not have been online yet.
            _ => {
                contact.next_try = now + RETRY_AFTER;
                return;
            }
        };
        for (sealed, _) in contact.outbox.iter().filter(|(sealed, _)| sealed.id == id) {
            self.unsaved.mark(Part::Outgoing(to, sealed.number));
        }
        contact.outbox.remove(|message| message.id == id);
        if let Some(position) = contact.advance(id, state) {
            self.unsaved.mark(Part::Message(to, position));
        }
    }
}
