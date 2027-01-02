// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A person we can write to, and what was said.

use crate::attachments::Attachment;
use crate::chains::Chains;
use crate::checking::Check;
use crate::devices::Peer;
use crate::fading::Wishes;
use crate::introducing::{Promise, Suggestion};
use crate::labels::Labels;
use crate::lists::{Following, Line};
use crate::noted::Notes;
use crate::portraits::Given;
use crate::receipts::Receipts;
use crate::records;
use crate::syncing::Shared;
use crate::who::{Standing, Who};
use alkanet_crypto_core::{Identity, PublicKey};
use alkanet_envelope_core::{Address, EventId, FormatError, Reader, Writer};
use alkanet_routes_core::{Mode, Queue};
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;

/// How far one of our messages got.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// On this device, until an allowed route works.
    Waiting,
    /// The other person's relay has it.
    Sent,
    /// The other person's device has it.
    Delivered,
    /// It could not be delivered, and we stopped trying.
    Failed,
    /// Written by the other person.
    Received,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub id: EventId,
    /// Milliseconds since 1970, according to its author.
    pub at: u64,
    /// Empty if something is attached.
    pub text: String,
    pub attachment: Option<Attachment>,
    pub notes: Notes,
    pub state: State,
}

/// Where a contact receives messages from us.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Destination {
    pub relay: String,
    pub address: Address,
}

/// A sealed event on its way.
#[derive(Clone, Debug)]
pub struct Outgoing {
    /// Larger than those of all messages before it in the outbox.
    pub number: u64,
    pub id: EventId,
    /// The message that this is a part of. Its own ID if it is all of it.
    pub of: EventId,
    pub envelope: Vec<u8>,
    /// Not sent before this time, by our clock. 0 if at once.
    pub after: u64,
}

/// What we chose about the updates of one contact (ADR-0066).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UpdateChoice {
    /// They get our updates.
    pub chosen: bool,
    /// We do not want their updates.
    pub hidden: bool,
}

#[derive(Debug)]
pub struct Contact {
    /// What we call this person. Nobody else can change it.
    pub name: String,
    /// What they call themselves, or empty if they did not say. It proves nothing.
    pub claimed: String,
    /// When they said so, by their clock.
    pub(crate) claimed_at: u64,
    /// The name that we told them, which is empty if we told none. `None` if they became a contact before we kept
    /// track of it.
    pub told: Option<String>,
    /// Which of our pictures they have (ADR-0062).
    pub given_picture: Given,
    /// When they gave us the picture that we keep, by their clock. `None` if we keep none.
    pub portrait: Option<u64>,
    /// When they last gave or took back a picture, by their clock.
    pub(crate) portrait_at: u64,
    pub mode: Mode,
    pub messages: Vec<Message>,
    /// How many messages arrived that could not be opened.
    pub unreadable: u32,
    /// When and how we compared codes with them, if we did.
    pub check: Option<Check>,
    /// The contact who introduced us. It says nothing about who they are.
    pub introduced_by: Option<Identity>,
    /// People whom this contact wants us to meet.
    pub suggestions: Vec<Suggestion>,
    /// Introductions to which this contact has to agree first.
    pub(crate) promises: Vec<Promise>,
    /// The keys of the invite that they used, until we agree to have this contact.
    pub(crate) request: Option<Vec<u8>>,
    /// Whether we asked at their public address, and they have not accepted us yet.
    pub asked: bool,
    /// How many of the messages we have looked at.
    pub(crate) read: usize,
    pub labels: Labels,
    /// Whether this contact may ring us, and we them. Off until the person allows it (ADR-0069).
    pub calls: bool,
    /// How long messages stay.
    pub wishes: Wishes,
    pub(crate) receipts: Receipts,
    /// News about their account, shown between the messages.
    pub lines: Vec<Line>,
    pub(crate) following: Following,
    pub(crate) who: Who,
    pub(crate) destination: Destination,
    pub(crate) outbox: Queue<Outgoing>,
    pub(crate) seen: BTreeSet<EventId>,
    pub(crate) next_try: u64,
    /// What we chose about updates with them. Nobody is told.
    pub updates: UpdateChoice,
    /// The other devices of this contact, by identity. See `devices.rs`.
    pub(crate) peers: BTreeMap<Identity, Peer>,
    /// When we met them, by the clock of the device that met them. 0 if saved before we kept it.
    pub(crate) met: u64,
    /// What our own devices share about this chat. See `syncing.rs`.
    pub(crate) shared: Shared,
    /// The numbered events with this account (ADR-0072).
    pub(crate) chains: Chains,
}

impl Contact {
    pub(crate) fn new(name: String, mode: Mode, destination: Destination, who: Who) -> Self {
        Self {
            name,
            claimed: String::new(),
            claimed_at: 0,
            told: Some(String::new()),
            given_picture: Given::Nothing,
            portrait: None,
            portrait_at: 0,
            mode,
            messages: Vec::new(),
            unreadable: 0,
            check: None,
            introduced_by: None,
            suggestions: Vec::new(),
            promises: Vec::new(),
            request: None,
            asked: false,
            read: 0,
            labels: Labels::default(),
            calls: false,
            wishes: Wishes::default(),
            receipts: Receipts::default(),
            lines: Vec::new(),
            following: Following::default(),
            who,
            destination,
            outbox: Queue::default(),
            seen: BTreeSet::new(),
            next_try: 0,
            updates: UpdateChoice::default(),
            peers: BTreeMap::new(),
            met: 0,
            shared: Shared::default(),
            chains: Chains::default(),
        }
    }

    /// Whether this contact is who we think. `with` is the name under which we know them.
    #[must_use]
    pub fn standing(&self, with: Identity) -> Standing {
        if self.request.is_some() {
            return Standing::Requested;
        }
        if self.chains.blocked {
            return Standing::Blocked;
        }
        self.who.standing(with)
    }

    /// Whether one of their devices seems to run twice, for example because someone copied it. The chat is
    /// blocked until the person asked them in another way (ADR-0072).
    #[must_use]
    pub const fn is_copied(&self) -> bool {
        self.chains.blocked
    }

    /// Our own devices that seem to run twice, and whose copies wrote to this chat.
    #[must_use]
    pub fn own_copied(&self) -> Vec<Identity> {
        self.chains.own_forked.iter().copied().collect()
    }

    /// The account that they have, or claim to have.
    #[must_use]
    pub const fn account(&self) -> Option<&PublicKey> {
        self.who.account()
    }

    /// Moves one of our messages forward, and returns its position. Late news never moves it back.
    pub(crate) fn advance(&mut self, id: EventId, state: State) -> Option<u64> {
        let ours = |message: &Message| message.id == id && message.state != State::Received;
        let position = self.messages.iter().position(ours)?;
        let message = self.messages.get_mut(position)?;
        if message.state == State::Delivered {
            return None;
        }
        message.state = state;
        u64::try_from(position).ok()
    }

    pub(crate) fn message(&self, position: u64) -> Option<&Message> {
        self.messages.get(usize::try_from(position).ok()?)
    }

    /// Adds a message to the end, and returns its position.
    pub(crate) fn append(&mut self, message: Message) -> u64 {
        if message.state == State::Received {
            self.arrived_read(message.id);
        }
        self.messages.push(message);
        self.messages.len() as u64 - 1
    }
}

impl Outgoing {
    pub(crate) fn write(&self, mode: Mode) -> Writer {
        records::write()
            .byte(records::mode_number(mode))
            .fixed(&self.id.0)
            .sized(&self.envelope)
            .fixed(&self.of.0)
            .number(self.after)
    }

    pub(crate) fn read(number: u64, value: &mut Reader<'_>) -> Result<(Self, Mode), FormatError> {
        let mode = records::read_mode(value)?;
        let id = EventId(value.fixed()?);
        let envelope = value.sized()?.to_vec();
        // Before there were pictures, every event stood for itself.
        let of = if value.is_empty() {
            id
        } else {
            EventId(value.fixed()?)
        };
        // Before updates, every event left at once.
        let after = if value.is_empty() { 0 } else { value.number()? };
        Ok((
            Self {
                number,
                id,
                of,
                envelope,
                after,
            },
            mode,
        ))
    }
}
