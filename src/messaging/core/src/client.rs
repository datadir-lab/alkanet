// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What a person can do.

use crate::contact::{Contact, Message, State};
use crate::mailbox::Mailbox;
use crate::records::Part;
use crate::saving::Unsaved;
use crate::who::Standing;
use crate::work::Running;
use alkanet_crypto_core::{CryptoError, Identity, Moment, Sessions};
use alkanet_envelope_core::{Body, Envelope, Event, EventId, FormatError};
use alkanet_identity_core::Own;
use alkanet_routes_core::{Mode, address};
use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

/// How long relays may keep our messages, in milliseconds.
const EXPIRES_AFTER: u64 = 14 * 24 * 3_600_000;

/// Who we are on this device.
#[derive(Clone, Debug)]
pub struct Profile {
    /// Told only to people for whom we chose that, see [`crate::Names`].
    pub name: String,
    /// The relay where we receive, with its key, see `alkanet_routes_core::address`.
    pub relay: String,
}

/// A relay that the mode of a chat cannot reach. In private mode, it needs an onion address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Obstacle {
    /// We cannot write.
    TheirRelay,
    /// We cannot receive.
    OurRelay,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandError {
    UnknownContact,
    /// This person is already a contact, or it is our own invite.
    AlreadyKnown,
    /// The invite is damaged or was changed.
    BadInvite,
    /// The invite is too old.
    Expired,
    /// The invite was used, or does not exist.
    UnknownInvite,
    /// We have not agreed yet to have this contact, see [`Client::allow`].
    NotAllowed,
    /// The text is too long.
    TooLong,
    /// The other device has not shown its account yet.
    Unconfirmed,
    /// Something is wrong with the account of this contact, see [`Standing::Blocked`].
    Blocked,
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
pub struct Client<S: Sessions> {
    pub(crate) sessions: S,
    pub(crate) own: Own<S::Key>,
    pub(crate) profile: Profile,
    pub(crate) mode: Mode,
    pub(crate) contacts: BTreeMap<Identity, Contact>,
    pub(crate) mailboxes: Vec<Mailbox>,
    pub(crate) running: BTreeMap<u64, Running>,
    pub(crate) requests: u64,
    pub(crate) unsaved: Unsaved,
}

impl<S: Sessions> Client<S> {
    /// Creates an account with this as its only device. `mode` applies to new contacts and unused invites.
    pub fn new(sessions: S, profile: Profile, mode: Mode, moment: Moment<'_>) -> Self {
        let own = Own::create(&sessions, moment);
        Self::with(sessions, own, profile, mode)
    }

    pub(crate) fn with(sessions: S, own: Own<S::Key>, profile: Profile, mode: Mode) -> Self {
        let mut unsaved = Unsaved::default();
        unsaved.mark(Part::Profile);
        for part in [Part::Keys, Part::Account, Part::Recovery] {
            unsaved.mark(part);
        }
        Self {
            sessions,
            own,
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
        self.sessions.identity()
    }

    pub const fn contacts(&self) -> &BTreeMap<Identity, Contact> {
        &self.contacts
    }

    /// Digits to compare with a contact, see [`Sessions::safety_number`].
    ///
    /// # Errors
    /// If there is no such contact, or we do not know yet that this device belongs to their account.
    pub fn safety_number(&self, with: Identity) -> Result<String, CommandError> {
        let contact = self.contacts.get(&with);
        let contact = contact.ok_or(CommandError::UnknownContact)?;
        let theirs = match (contact.standing(with), contact.who.account()) {
            (Standing::Confirmed, Some(theirs)) => theirs,
            (Standing::Blocked, _) => return Err(CommandError::Blocked),
            _ => return Err(CommandError::Unconfirmed),
        };
        Ok(self.sessions.safety_number([self.own.id(), theirs])?)
    }

    /// Why nothing gets through to a contact, or from them, however long we wait.
    #[must_use]
    pub fn obstacle(&self, with: Identity) -> Option<Obstacle> {
        let contact = self.contacts.get(&with)?;
        let leads_to = |relay: &str| {
            let routes = [Mode::Fast, Mode::Private];
            let mut allowed = routes.iter().filter(|route| route.satisfies(contact.mode));
            allowed.any(|route| address(relay, *route).is_some())
        };
        if !leads_to(&contact.destination.relay) {
            Some(Obstacle::TheirRelay)
        } else if !leads_to(&self.profile.relay) {
            Some(Obstacle::OurRelay)
        } else {
            None
        }
    }

    /// Writes a message. It waits here until a route allows it.
    ///
    /// # Errors
    /// If there is no such contact, their account is blocked, or the text is too long.
    pub fn write(
        &mut self,
        to: Identity,
        text: &str,
        mut moment: Moment<'_>,
    ) -> Result<EventId, CommandError> {
        let contact = self.contacts.get(&to);
        if contact.is_some_and(|contact| contact.standing(to) == Standing::Blocked) {
            return Err(CommandError::Blocked);
        }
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
        if contact.request.is_some() {
            return Err(CommandError::NotAllowed);
        }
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
}
