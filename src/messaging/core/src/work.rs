// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Requests to relays: which are due, and what their answers mean.

use crate::client::Client;
use crate::contact::State;
use crate::records::Part;
use crate::who::Standing;
use alkanet_crypto_core::{Identity, Moment, Sessions};
use alkanet_envelope_core::{Address, EventId};
use alkanet_relays_core::{Refusal, Request as RelayRequest, Response, Secret};
use alkanet_routes_core::Mode;
use alloc::string::String;
use alloc::vec::Vec;

/// Times in milliseconds.
const GIVE_UP_AFTER: u64 = 20_000;
const RETRY_AFTER: u64 = 5_000;
const LOOK_AGAIN_AFTER: u64 = 2_000;

/// Something the app has to send to a relay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    /// Pass this to [`Client::answer`].
    pub id: u64,
    /// The relay, as host and port.
    pub relay: String,
    /// The route to use. The app must not use any other.
    pub mode: Mode,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    /// Create the mailbox, or fetch from it.
    Mailbox(Address),
    /// Drop off a message for a contact.
    Message(Identity, EventId),
}

#[derive(Clone, Copy, Debug)]
pub struct Running {
    job: Job,
    until: u64,
}

/// A place where one contact, or whoever uses an invite, leaves messages for us.
#[derive(Debug)]
pub struct Mailbox {
    pub address: Address,
    pub secret: Secret,
    pub owner: Option<Identity>,
    /// The public keys of the invite, until someone uses it. Whoever does has to sign them.
    pub invite: Vec<u8>,
    open: bool,
    done: Option<u64>,
    next_look: u64,
}

impl Mailbox {
    pub const fn new(
        address: Address,
        secret: Secret,
        owner: Option<Identity>,
        invite: Vec<u8>,
    ) -> Self {
        Self {
            address,
            secret,
            owner,
            invite,
            open: false,
            done: None,
            next_look: 0,
        }
    }

    fn request(&self) -> Vec<u8> {
        let (address, secret) = (self.address, self.secret);
        if self.open {
            RelayRequest::Next {
                address,
                secret,
                done: self.done,
            }
            .encode()
        } else {
            RelayRequest::Open { address, secret }.encode()
        }
    }
}

impl<S: Sessions> Client<S> {
    /// The requests to send now, given the routes that work. Call it regularly and after every command.
    pub fn due(&mut self, now: u64, routes: &[Mode]) -> Vec<Request> {
        self.running.retain(|_, running| running.until > now);
        let mut found = self.due_mailboxes(now, routes);
        found.extend(self.due_messages(now, routes));
        let mut requests = Vec::new();
        for (job, mode, relay, bytes) in found {
            self.requests += 1;
            let until = now + GIVE_UP_AFTER;
            self.running.insert(self.requests, Running { job, until });
            requests.push(Request {
                id: self.requests,
                relay,
                mode,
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
        let response = answer.and_then(|bytes| Response::decode(bytes).ok());
        match running.job {
            Job::Mailbox(address) => self.mailbox_answered(address, response, moment),
            Job::Message(to, id) => self.message_answered(to, id, response.as_ref(), moment.now),
        }
    }

    fn is_running(&self, job: Job) -> bool {
        self.running.values().any(|running| running.job == job)
    }

    fn due_mailboxes(&self, now: u64, routes: &[Mode]) -> Vec<(Job, Mode, String, Vec<u8>)> {
        let mut due = Vec::new();
        for mailbox in &self.mailboxes {
            let contact = mailbox.owner.and_then(|owner| self.contacts.get(&owner));
            let needed = contact.map_or(self.mode, |contact| contact.mode);
            let job = Job::Mailbox(mailbox.address);
            if mailbox.next_look <= now
                && !self.is_running(job)
                && let Some(mode) = needed.choose(routes)
            {
                due.push((job, mode, self.profile.relay.clone(), mailbox.request()));
            }
        }
        due
    }

    fn due_messages(&self, now: u64, routes: &[Mode]) -> Vec<(Job, Mode, String, Vec<u8>)> {
        let mut due = Vec::new();
        for (identity, contact) in &self.contacts {
            if contact.standing(*identity) == Standing::Blocked {
                continue;
            }
            if let Some((message, mode)) = contact.outbox.next_allowed(routes) {
                let job = Job::Message(*identity, message.id);
                if contact.next_try <= now && !self.is_running(job) {
                    let relay = contact.destination.relay.clone();
                    due.push((job, mode, relay, message.envelope.clone()));
                }
            }
        }
        for (.., bytes) in &mut due {
            *bytes = RelayRequest::Drop {
                envelope: core::mem::take(bytes),
            }
            .encode();
        }
        due
    }

    fn mailbox_answered(
        &mut self,
        address: Address,
        response: Option<Response>,
        moment: Moment<'_>,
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
            Some(Response::Empty) => mailbox.next_look = now + LOOK_AGAIN_AFTER,
            Some(Response::Envelope { number, envelope }) => {
                mailbox.done = Some(number);
                self.receive(address, &envelope, moment);
            }
            Some(Response::Refused(Refusal::NoAccess)) => {
                // The relay lost the mailbox, for example in a restart.
                mailbox.open = false;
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
