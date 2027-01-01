// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What a person can do.

use crate::attachments::Attachment;
use crate::contact::{Contact, Message, State};
use crate::habits::Habits;
use crate::mailbox::Mailbox;
use crate::noted::Notes;
use crate::portraits::Portrait;
use crate::records::Part;
use crate::saving::Unsaved;
use crate::searching::Search;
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
    /// They have not accepted us yet, so we cannot write.
    NotAccepted,
    /// This account has private chats, so it cannot have a public address.
    NotSeparate,
    /// The text is too long.
    TooLong,
    /// The other device has not shown its account yet.
    Unconfirmed,
    /// The message is gone, is not ours, or cannot be changed any more.
    NotPossible,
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
    pub(crate) searches: Vec<Search>,
    /// Whether this account is only for a public address.
    pub(crate) is_public: bool,
    pub(crate) habits: Habits,
    pub(crate) portrait: Portrait,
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
            searches: Vec::new(),
            is_public: false,
            habits: Habits::default(),
            portrait: Portrait::default(),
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
        moment: Moment<'_>,
    ) -> Result<EventId, CommandError> {
        self.say(
            to,
            Body::Text(text.to_string()),
            (text, Notes::default()),
            moment,
        )
    }

    /// Sends a text, and shows it here too.
    pub(crate) fn say(
        &mut self,
        to: Identity,
        body: Body,
        (text, notes): (&str, Notes),
        mut moment: Moment<'_>,
    ) -> Result<EventId, CommandError> {
        self.check_open(to)?;
        let contact = self.contacts.get(&to);
        let contact = contact.ok_or(CommandError::UnknownContact)?;
        let (body, ends_at) = (
            contact.wishes.shorten(body),
            contact.end_of_ours(moment.now),
        );
        let id = self.send(to, body, &mut moment)?;
        self.send_receipts(to, &mut moment);
        let message = Message {
            id,
            at: moment.now,
            text: text.to_string(),
            attachment: None,
            notes: Notes { ends_at, ..notes },
            state: State::Waiting,
        };
        self.append(to, message)?;
        Ok(id)
    }

    pub(crate) fn check_open(&self, to: Identity) -> Result<(), CommandError> {
        let contact = self.contacts.get(&to).ok_or(CommandError::UnknownContact)?;
        if contact.standing(to) == Standing::Blocked {
            return Err(CommandError::Blocked);
        }
        Ok(())
    }

    /// Shows a message in the chat, and returns its position.
    pub(crate) fn append(&mut self, with: Identity, message: Message) -> Result<u64, CommandError> {
        let contact = self.contacts.get_mut(&with);
        let contact = contact.ok_or(CommandError::UnknownContact)?;
        let is_noted = message.notes != Notes::default();
        let pieces: Vec<u8> = message
            .attachment
            .iter()
            .flat_map(Attachment::numbers)
            .collect();
        let position = contact.append(message);
        self.unsaved.mark(Part::Message(with, position));
        if is_noted {
            self.unsaved.mark(Part::Notes(with, position));
        }
        for piece in pieces {
            self.unsaved.mark(Part::Piece(with, position, piece));
        }
        Ok(position)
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
        self.send_part(to, None, body, moment)
    }

    /// Sends an event that belongs to the message `of`, or stands for itself.
    pub(crate) fn send_part(
        &mut self,
        to: Identity,
        of: Option<EventId>,
        body: Body,
        moment: &mut Moment<'_>,
    ) -> Result<EventId, CommandError> {
        let lists = self.lists_for(to);
        let contact = self
            .contacts
            .get_mut(&to)
            .ok_or(CommandError::UnknownContact)?;
        contact.check_agreed()?;
        let id = EventId(moment.bytes());
        let event = Event {
            id,
            at: moment.now,
            lists,
            body,
        }
        .encode()?;
        self.unsaved.mark(Part::Session(to));
        let envelope = Envelope {
            to: contact.destination.address,
            expires_at: moment.now + EXPIRES_AFTER,
            sealed: self.sessions.seal(to, &event, moment.again())?,
        };
        let number = contact.queue([id, of.unwrap_or(id)], envelope.encode()?);
        self.unsaved.mark(Part::Outgoing(to, number));
        Ok(id)
    }
}
