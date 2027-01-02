// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Envelopes from our mailboxes.

use crate::attachments::Piece;
use crate::client::Client;
use crate::contact::{Message, State};
use crate::meeting::Hello;
use crate::names::tidy;
use crate::noted::Notes;
use crate::records::Part;
use crate::who::{Standing, Who};
use alkanet_crypto_core::{CryptoError, Identity, Moment, Sessions};
use alkanet_envelope_core::{About, Address, Between, Body, Envelope, Event, EventId};
use alloc::string::String;
use alloc::vec::Vec;

impl<S: Sessions> Client<S> {
    /// Handles an envelope. Whatever is wrong with it, it must not stop later ones from arriving.
    pub(crate) fn receive(&mut self, address: Address, envelope: &[u8], mut moment: Moment<'_>) {
        let sealed = match Envelope::decode(envelope) {
            Ok(envelope) if envelope.to == address => envelope.sealed,
            _ => {
                self.spoil(address);
                let owner = self.owner(address);
                return self.unreadable(owner.and_then(|owner| self.chat_of(owner)));
            }
        };
        let Some(owner) = self.owner(address) else {
            let waits = self.receive_first(address, &sealed, &mut moment);
            // An invite is used once. The first part of a hello uses it, and the other parts follow.
            if self.owner(address).is_none() && !waits {
                self.spoil(address);
            }
            return;
        };
        // The session is with the device, and the chat is named after the device we met first.
        let chat = self.chat_of(owner).unwrap_or(owner);
        // Another device of an account starts its session in the mailbox that we opened for it, and only it.
        let expected = self.sessions.save_session(owner).is_ok().then_some(owner);
        if expected.is_none() && self.sessions.sender(&sealed) != Some(owner) {
            return self.unreadable(Some(chat));
        }
        let account = (!self.own_listed().contains(&owner)).then_some(chat);
        match self.sessions.open(expected, &sealed, moment.again()) {
            // It arrived before, and the relay did not hear that we have it. Or a copy of the device wrote other
            // bytes with the same message key (ADR-0072).
            Err(CryptoError::Repeated) => self.repeated((owner, account), &sealed, moment.now),
            Ok((sender, padded)) if sender == owner => {
                self.envelope_opened((owner, account), &sealed);
                match Event::decode(&padded) {
                    Ok(event) => {
                        self.chained((owner, account), &padded, &event, moment.now);
                        self.opened(address, (owner, chat), event, &mut moment);
                    }
                    Err(_) => self.unreadable(Some(chat)),
                }
            }
            Ok(_) | Err(_) => self.unreadable(Some(chat)),
        }
    }

    /// Handles an event from the device `owner` of the chat `chat`, or of our own account.
    fn opened(
        &mut self,
        address: Address,
        (owner, chat): (Identity, Identity),
        event: Event,
        moment: &mut Moment<'_>,
    ) {
        self.unsaved.mark(Part::Session(owner));
        if self.own_listed().contains(&owner) {
            if let Body::Between(between) = event.body {
                if let Between::OwnCopy { chat, .. } = &*between {
                    self.own_copy_from(owner, Identity(*chat));
                }
                self.own_event(owner, (event.id, event.at), *between, moment);
            }
            return;
        }
        let listed = match self.contacts.get(&chat).map(|contact| &contact.who) {
            Some(Who::Known(account)) => account.devices(moment.now).contains(&owner),
            _ => false,
        };
        if owner != chat && !listed {
            // A device that the contact's list does not name, or no longer names.
            return self.unreadable(Some(chat));
        }
        if let Some(lists) = event.lists {
            self.heard_lists(chat, lists, moment);
        }
        match event.body {
            Body::Between(between) if matches!(*between, Between::Invite { .. }) => {
                self.device_invite((owner, event.at), *between, moment);
            }
            // Only our own devices may change or delete our chats.
            Body::Between(_) => self.unreadable(Some(chat)),
            _ => self.unpack(address, chat, event, moment),
        }
    }

    /// A message from someone with one of our invites; counts only if it introduces them. True while parts wait.
    fn receive_first(&mut self, address: Address, sealed: &[u8], moment: &mut Moment<'_>) -> bool {
        let Some(sender) = self.sessions.sender(sealed) else {
            return false;
        };
        let before = self.sessions.save_session(sender);
        let Ok((from, event)) = self.sessions.open(None, sealed, moment.again()) else {
            return false;
        };
        self.unsaved.mark(Part::Keys);
        self.unsaved.mark(Part::Session(from));
        let decoded = Event::decode(&event).map(|event| (event.at, event.body));
        let at = decoded.as_ref().map_or(0, |(at, _)| *at);
        let body = decoded.map(|(_, body)| body);
        // The first part of a hello keeps the session, so that the other parts can be opened.
        let body = body
            .ok()
            .and_then(|body| self.joined(from, body, moment.now));
        if body.is_none() && self.joinings.waits_for(from) && !self.contacts.contains_key(&from) {
            return true;
        }
        if let Some(Ok(hello)) = body.map(Hello::read)
            && self.introduced(address, (from, at), hello, moment)
        {
            // A new session is a new start, for example after they deleted the chat and came back. A relay may
            // send this first message again, which must say nothing.
            self.restart_chain(from);
            let account =
                (!self.own_listed().contains(&from)).then(|| self.chat_of(from).unwrap_or(from));
            self.envelope_opened((from, account), sealed);
            return false;
        }
        // Whoever pretends to be a contact must not exchange the session with the real one.
        self.sessions.forget(from);
        if let Ok(before) = before {
            // We wrote it a moment ago. If it cannot be read, there is no session, and nothing is sent.
            let _ = self.sessions.restore_session(from, &before);
        }
        false
    }

    fn owner(&self, address: Address) -> Option<Identity> {
        let mut mailboxes = self.mailboxes.iter();
        let mailbox = mailboxes.find(|mailbox| mailbox.address == address);
        mailbox.and_then(|mailbox| mailbox.owner)
    }

    pub(crate) fn unreadable(&mut self, owner: Option<Identity>) {
        if let Some(contact) = owner.and_then(|owner| self.contacts.get_mut(&owner)) {
            contact.unreadable += 1;
        }
        if let Some(owner) = owner {
            self.unsaved.mark(Part::Contact(owner));
        }
    }

    fn confirmed(&mut self, from: Identity, ids: Vec<EventId>) {
        let Some(contact) = self.contacts.get_mut(&from) else {
            return;
        };
        for id in ids {
            if let Some(position) = contact.advance(id, State::Delivered) {
                self.unsaved.mark(Part::Message(from, position));
            }
        }
    }

    /// A late message does not bring an older name back.
    /// Only what they call themselves changes. Our own name for them stays, see ADR-0036.
    fn renamed(&mut self, from: Identity, name: &str, at: u64) {
        let contact = self.contacts.get_mut(&from);
        if let Some(contact) = contact.filter(|contact| contact.claimed_at <= at) {
            (contact.claimed, contact.claimed_at) = (tidy(name), at);
            self.unsaved.mark(Part::Contact(from));
        }
    }

    /// Pieces of pictures and voices, calls, and pictures of the author. Gives back any other body.
    fn about_the_chat(
        &mut self,
        from: Identity,
        body: Body,
        at: u64,
        moment: &mut Moment<'_>,
    ) -> Option<Body> {
        match Piece::read(body, at) {
            Ok(piece) => self.piece_arrived(from, piece, moment),
            Err(Body::Call(signal)) => self.signalled(from, &signal, at, moment.now),
            Err(Body::Portrait(picture)) => self.portrait_arrived(from, picture, at),
            Err(body) => return Some(body),
        }
        None
    }

    pub(crate) fn happened(
        &mut self,
        address: Address,
        from: Identity,
        event: Event,
        moment: &mut Moment<'_>,
    ) {
        let Some(body) = self.introductions(address, (from, event.at), event.body, moment) else {
            return;
        };
        let Some(contact) = self.contacts.get_mut(&from) else {
            return;
        };
        if contact.standing(from) == Standing::Blocked {
            return self.unreadable(Some(from));
        }
        if !contact.seen.insert(event.id) {
            return;
        }
        let Some(body) = self.about_the_chat(from, body, event.at, moment) else {
            return;
        };
        let (text, answers) = match body {
            Body::Delivered(ids) => return self.confirmed(from, ids),
            Body::Timer(life) => return self.wished(from, life, event.at),
            Body::Name(name) => return self.renamed(from, &name, event.at),
            Body::Suggest {
                number,
                name,
                invite,
            } => return self.suggested(from, number, &name, invite),
            Body::Agree { number, invite } => return self.agreed(from, number, &invite, moment),
            Body::About {
                of,
                what: About::Reply(text),
            } => (text, Some(of)),
            Body::About { of, what } => return self.note_arrived(from, of, what, event.at),
            // From a newer version, which has nothing to say to this one.
            Body::Unknown { fallback } if fallback.is_empty() => return,
            Body::Text(text) | Body::Unknown { fallback: text } => (text, None),
            Body::Hello { .. }
            | Body::Account(_)
            | Body::Piece { .. }
            | Body::Call(_)
            | Body::Portrait(_)
            | Body::AccountPart(_)
            | Body::Brief { .. }
            | Body::Once(_)
            | Body::Forwarded(_)
            | Body::Between(_) => {
                return;
            }
        };
        self.said(from, (event.id, event.at), (text, answers), moment);
    }

    /// Handles a hello or an account, and returns every other body.
    fn introductions(
        &mut self,
        address: Address,
        (from, at): (Identity, u64),
        body: Body,
        moment: &mut Moment<'_>,
    ) -> Option<Body> {
        match Hello::read(body) {
            Ok(hello) => {
                self.introduced(address, (from, at), hello, moment);
                None
            }
            Err(Body::Account(account)) => {
                self.account_shown(from, &account, moment);
                None
            }
            Err(body) => Some(body),
        }
    }

    fn said(
        &mut self,
        from: Identity,
        (id, at): (EventId, u64),
        (text, answers): (String, Option<EventId>),
        moment: &mut Moment<'_>,
    ) {
        let Some(contact) = self.contacts.get_mut(&from) else {
            return;
        };
        let state = State::Received;
        let position = contact.append(Message {
            id,
            at,
            text,
            attachment: None,
            notes: Notes {
                answers,
                ..Notes::default()
            },
            state,
        });
        self.unsaved.mark(Part::Message(from, position));
        if answers.is_some() {
            self.unsaved.mark(Part::Notes(from, position));
        }
        self.arrived(from, id, moment);
    }
}
