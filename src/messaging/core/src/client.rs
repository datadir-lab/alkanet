// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What a person can do.

use crate::attachments::Attachment;
use crate::calling::Call;
use crate::chains::Chains;
use crate::contact::{Contact, Message, State};
use crate::devices::{Peer, outgoing_part};
use crate::habits::Habits;
use crate::joining::Joinings;
use crate::mailbox::Mailbox;
use crate::moves::Moving;
use crate::noted::Notes;
use crate::portraits::Portrait;
use crate::profile::Profile;
use crate::records::Part;
use crate::saving::Unsaved;
use crate::searching::Search;
use crate::syncing::Marker;
use crate::versions::Kind;
use crate::who::Standing;
use crate::work::Running;
use alkanet_crypto_core::{CryptoError, Identity, Moment, Sessions};
use alkanet_envelope_core::{Between, Body, EventId, FormatError};
use alkanet_identity_core::Own;
use alkanet_routes_core::Mode;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::ToString;
use alloc::vec::Vec;

/// How long relays may keep our messages, in milliseconds.
pub(crate) const EXPIRES_AFTER: u64 = 14 * 24 * 3_600_000;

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
    /// Our account changed so often that its card does not fit on a public address.
    TooManyChanges,
    /// The relay address has no whole key, or no route that this app can use.
    BadRelay,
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
    /// The one call that rings or runs. Only in memory.
    pub(crate) call: Option<Call>,
    pub(crate) requests: u64,
    pub(crate) unsaved: Unsaved,
    /// Our own other devices, see `between.rs`.
    pub(crate) own_devices: BTreeMap<Identity, Peer>,
    /// Devices to which we offered a session since the start.
    pub(crate) offered: BTreeSet<Identity>,
    /// Which own device we told about which chat since the start.
    pub(crate) told: BTreeSet<(Identity, Identity)>,
    /// Chats that we deleted, so that our other devices do not bring them back. See `syncing.rs`.
    pub(crate) deleted: Vec<Marker>,
    /// Events about chats that wait for an own device, see `unsent.rs`.
    pub(crate) unsent: Vec<(Identity, Between)>,
    /// When to try sealing them again after a failure. Not saved.
    pub(crate) unsent_retry_at: u64,
    /// The numbered events between our own devices (ADR-0072).
    pub(crate) own_chains: Chains,
    /// Accounts in parts that are not complete yet. Never saved.
    pub(crate) joinings: Joinings,
    /// A move to another relay that is not finished, see `moving.rs`.
    pub(crate) moving: Moving,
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
            call: None,
            requests: 0,
            unsaved,
            own_devices: BTreeMap::new(),
            offered: BTreeSet::new(),
            told: BTreeSet::new(),
            deleted: Vec::new(),
            unsent: Vec::new(),
            unsent_retry_at: 0,
            own_chains: Chains::default(),
            joinings: Joinings::default(),
            moving: Moving::default(),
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
        if !self.contacts.contains_key(&with) {
            return Err(CommandError::UnknownContact);
        }
        self.apply_mode(with, mode);
        self.changed(with, Kind::Mode);
        Ok(())
    }

    /// Changes the mode, here or from another own device. A stricter one also applies to waiting messages.
    pub(crate) fn apply_mode(&mut self, with: Identity, mode: Mode) {
        let Some(contact) = self.contacts.get_mut(&with) else {
            return;
        };
        contact.mode = mode;
        self.unsaved.mark(Part::Contact(with));
        for (device, outbox) in contact.outboxes(with) {
            outbox.tighten(mode);
            let waiting = outbox.iter().map(|(sealed, _)| sealed.number);
            waiting.for_each(|number| self.unsaved.mark(outgoing_part((with, device), number)));
        }
    }
}
