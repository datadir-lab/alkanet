// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What a person can do.

use crate::contact::{Contact, Destination, Message, State};
use crate::records::Part;
use crate::saving::Unsaved;
use crate::work::{Mailbox, Running};
use alkanet_crypto_core::{CryptoError, Identity, Moment, Sessions};
use alkanet_envelope_core::{Address, Body, Envelope, Event, EventId, FormatError};
use alkanet_identity_core::Invite;
use alkanet_relays_core::Secret;
use alkanet_routes_core::Mode;
use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

/// How long relays may keep our messages, in milliseconds.
const EXPIRES_AFTER: u64 = 14 * 24 * 3_600_000;

/// What we tell the people we talk to.
#[derive(Clone, Debug)]
pub struct Profile {
    pub name: String,
    /// The relay where we receive, as host and port.
    pub relay: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandError {
    UnknownContact,
    /// This person is already a contact, or it is our own invite.
    AlreadyKnown,
    /// The invite is damaged or was changed.
    BadInvite,
    /// The text is too long.
    TooLong,
    Encryption(CryptoError),
}

impl From<FormatError> for CommandError {
    fn from(_: FormatError) -> Self {
        Self::TooLong
    }
}

impl From<CryptoError> for CommandError {
    fn from(error: CryptoError) -> Self {
        Self::Encryption(error)
    }
}

/// One person's device: contacts, chats and unfinished work. It does no I/O.
pub struct Client<S> {
    pub(crate) sessions: S,
    pub(crate) profile: Profile,
    pub(crate) mode: Mode,
    pub(crate) contacts: BTreeMap<Identity, Contact>,
    pub(crate) mailboxes: Vec<Mailbox>,
    pub(crate) running: BTreeMap<u64, Running>,
    pub(crate) requests: u64,
    pub(crate) unsaved: Unsaved,
}

impl<S: Sessions> Client<S> {
    /// `mode` applies to new contacts and unused invites.
    pub fn new(sessions: S, profile: Profile, mode: Mode) -> Self {
        let mut unsaved = Unsaved::default();
        unsaved.mark(Part::Profile);
        unsaved.mark(Part::Keys);
        Self {
            sessions,
            profile,
            mode,
            contacts: BTreeMap::new(),
            mailboxes: Vec::new(),
            running: BTreeMap::new(),
            requests: 0,
            unsaved,
        }
    }

    pub const fn profile(&self) -> &Profile {
        &self.profile
    }

    pub fn me(&self) -> Identity {
        self.sessions.me()
    }

    pub const fn contacts(&self) -> &BTreeMap<Identity, Contact> {
        &self.contacts
    }

    /// Digits to compare with a contact, see [`Sessions::safety_number`].
    ///
    /// # Errors
    /// If the identity is not a valid key.
    pub fn safety_number(&self, contact: Identity) -> Result<String, CryptoError> {
        self.sessions.safety_number(contact)
    }

    /// Creates an invite for one person.
    ///
    /// # Errors
    /// If keys cannot be created.
    pub fn invite(&mut self, mut moment: Moment<'_>) -> Result<Invite, CryptoError> {
        let keys = self.sessions.publish_keys(moment.again())?;
        self.unsaved.mark(Part::Keys);
        let address = self.open_mailbox(None, &mut moment);
        let relay = self.profile.relay.clone();
        Ok(Invite {
            relay,
            address,
            keys,
        })
    }

    /// Adds the person who made `invite`, and introduces us to them.
    ///
    /// # Errors
    /// If the invite is damaged, or we already know this person.
    pub fn accept(
        &mut self,
        invite: &Invite,
        name: &str,
        mut moment: Moment<'_>,
    ) -> Result<Identity, CommandError> {
        let owner = self.sessions.owner(&invite.keys);
        let owner = owner.map_err(|_| CommandError::BadInvite)?;
        if owner == self.me() || self.contacts.contains_key(&owner) {
            return Err(CommandError::AlreadyKnown);
        }
        let started = self.sessions.start(&invite.keys, moment.again());
        started.map_err(|_| CommandError::BadInvite)?;
        let destination = Destination {
            relay: invite.relay.clone(),
            address: invite.address,
        };
        let contact = Contact::new(name.to_string(), self.mode, destination);
        self.contacts.insert(owner, contact);
        self.unsaved.mark(Part::Contact(owner));
        self.unsaved.mark(Part::Session(owner));
        let hello = Body::Hello {
            name: self.profile.name.clone(),
            relay: self.profile.relay.clone(),
            reply_to: self.open_mailbox(Some(owner), &mut moment),
        };
        self.send(owner, hello, &mut moment)?;
        Ok(owner)
    }

    /// Writes a message. It waits here until a route allows it.
    ///
    /// # Errors
    /// If there is no such contact, or the text is too long.
    pub fn write(
        &mut self,
        to: Identity,
        text: &str,
        mut moment: Moment<'_>,
    ) -> Result<EventId, CommandError> {
        let id = self.send(to, Body::Text(text.to_string()), &mut moment)?;
        let contact = self
            .contacts
            .get_mut(&to)
            .ok_or(CommandError::UnknownContact)?;
        let position = contact.append(Message {
            id,
            at: moment.now,
            text: text.to_string(),
            state: State::Waiting,
        });
        self.unsaved.mark(Part::Message(to, position));
        Ok(id)
    }

    /// Changes how messages to a contact travel. A stricter mode also applies to waiting messages. A
    /// weaker one applies only to new messages (ADR-0013).
    ///
    /// # Errors
    /// If there is no such contact.
    pub fn set_mode(&mut self, with: Identity, mode: Mode) -> Result<(), CommandError> {
        let contact = self
            .contacts
            .get_mut(&with)
            .ok_or(CommandError::UnknownContact)?;
        contact.mode = mode;
        contact.outbox.tighten(mode);
        self.unsaved.mark(Part::Contact(with));
        for (sealed, _) in contact.outbox.iter() {
            self.unsaved.mark(Part::Outgoing(with, sealed.number));
        }
        Ok(())
    }

    pub(crate) fn send(
        &mut self,
        to: Identity,
        body: Body,
        moment: &mut Moment<'_>,
    ) -> Result<EventId, CommandError> {
        let contact = self
            .contacts
            .get_mut(&to)
            .ok_or(CommandError::UnknownContact)?;
        let id = EventId(moment.bytes());
        let event = Event {
            id,
            at: moment.now,
            body,
        }
        .encode()?;
        self.unsaved.mark(Part::Session(to));
        let envelope = Envelope {
            to: contact.destination.address,
            expires_at: moment.now + EXPIRES_AFTER,
            sealed: self.sessions.seal(to, &event, moment.again())?,
        };
        let number = contact.queue(id, envelope.encode()?);
        self.unsaved.mark(Part::Outgoing(to, number));
        Ok(id)
    }

    fn open_mailbox(&mut self, owner: Option<Identity>, moment: &mut Moment<'_>) -> Address {
        let (address, secret) = (Address(moment.bytes()), Secret(moment.bytes()));
        self.mailboxes.push(Mailbox::new(address, secret, owner));
        self.unsaved.mark(Part::Mailbox(owner, address));
        address
    }
}
