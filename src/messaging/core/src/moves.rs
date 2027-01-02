// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What is kept about a move to another relay, and how far it has come. See `moving.rs` (ADR-0073).

use crate::client::Client;
use crate::records;
use alkanet_crypto_core::{Identity, Sessions};
use alkanet_envelope_core::{Address, FormatError, Reader, Writer};
use alkanet_routes_core::{Mode, address};
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

/// A new mailbox that replaces an old one of the same device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Step {
    pub(crate) device: Identity,
    pub(crate) old: Address,
    pub(crate) new: Address,
    /// Which move made it. A later move has a higher number.
    pub(crate) generation: u64,
    /// Whether the device was told about the new mailbox.
    pub(crate) announced: bool,
    /// Whether an envelope of the device arrived in the new mailbox, or in a later one.
    pub(crate) arrived: bool,
}

/// Where our mailboxes are while we move, and what devices told us about theirs. Saved as [`Part::Moving`].
#[derive(Clone, Debug, Default)]
pub(crate) struct Moving {
    /// The relay of every mailbox that is not at our current relay. Records from before moves had none.
    pub(crate) elsewhere: BTreeMap<Address, String>,
    pub(crate) steps: Vec<Step>,
    /// When each device last told us where it receives, by its clock. An older news never wins (rule 8).
    pub(crate) heard: BTreeMap<Identity, u64>,
    /// How many moves were made.
    pub(crate) moves: u64,
}

/// How far a move has come, by contact. Our own devices are not counted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Moves {
    /// The contacts that write to the new relay.
    pub moved: Vec<Identity>,
    /// The contacts that still write to an old relay.
    pub waiting: Vec<Identity>,
}

impl Moving {
    pub(crate) fn write(&self) -> Option<Writer> {
        if self.elsewhere.is_empty() && self.steps.is_empty() && self.heard.is_empty() {
            return None;
        }
        let mut writer = records::write().number(self.moves);
        writer = writer.number(self.elsewhere.len() as u64);
        for (address, relay) in &self.elsewhere {
            writer = writer.fixed(&address.0).sized(relay.as_bytes());
        }
        writer = writer.number(self.steps.len() as u64);
        for step in &self.steps {
            writer = writer
                .fixed(&step.device.0)
                .fixed(&step.old.0)
                .fixed(&step.new.0)
                .number(step.generation)
                .byte(step.announced.into())
                .byte(step.arrived.into());
        }
        writer = writer.number(self.heard.len() as u64);
        for (device, at) in &self.heard {
            writer = writer.fixed(&device.0).number(*at);
        }
        Some(writer)
    }

    pub(crate) fn read(value: &mut Reader<'_>) -> Result<Self, FormatError> {
        let mut moving = Self {
            moves: value.number()?,
            ..Self::default()
        };
        for _ in 0..value.number()? {
            let address = Address(value.fixed()?);
            moving.elsewhere.insert(address, value.text()?);
        }
        for _ in 0..value.number()? {
            moving.steps.push(Step {
                device: Identity(value.fixed()?),
                old: Address(value.fixed()?),
                new: Address(value.fixed()?),
                generation: value.number()?,
                announced: flag(value)?,
                arrived: flag(value)?,
            });
        }
        for _ in 0..value.number()? {
            let device = Identity(value.fixed()?);
            moving.heard.insert(device, value.number()?);
        }
        Ok(moving)
    }
}

fn flag(value: &mut Reader<'_>) -> Result<bool, FormatError> {
    match value.byte()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(FormatError::Invalid),
    }
}

impl<S: Sessions> Client<S> {
    /// How far our move to another relay has come, or `None` if every contact writes to our relay.
    #[must_use]
    pub fn moves(&self) -> Option<Moves> {
        let mut chats: BTreeMap<Identity, bool> = BTreeMap::new();
        for step in &self.moving.steps {
            if self.own_devices.contains_key(&step.device)
                || self.own_listed().contains(&step.device)
            {
                continue;
            }
            let chat = self.chat_of(step.device).unwrap_or(step.device);
            if !self.contacts.contains_key(&chat) {
                continue;
            }
            let moved = chats.entry(chat).or_insert(true);
            *moved = *moved && step.arrived;
        }
        if chats.is_empty() {
            return None;
        }
        let mut moves = Moves::default();
        for (chat, moved) in chats {
            if moved {
                &mut moves.moved
            } else {
                &mut moves.waiting
            }
            .push(chat);
        }
        Some(moves)
    }

    /// Whether we could receive in private mode, but use fast mode. The app offers to change it, and never
    /// changes it by itself.
    #[must_use]
    pub fn could_be_private(&self) -> bool {
        self.mode == Mode::Fast && address(&self.profile.relay, Mode::Private).is_some()
    }

    /// The mode of new contacts and unused invites.
    #[must_use]
    pub const fn default_mode(&self) -> Mode {
        self.mode
    }

    /// Changes the mode of new contacts and unused invites. Contacts keep theirs, see [`Client::set_mode`].
    pub fn set_default_mode(&mut self, mode: Mode) {
        self.mode = mode;
        self.unsaved.mark(crate::records::Part::Profile);
    }

    /// The relays of our public addresses that are not ours any more.
    #[must_use]
    pub fn public_elsewhere(&self) -> Vec<String> {
        let mailboxes = self.mailboxes.iter().filter(|it| it.listing.is_some());
        let mut relays: Vec<String> = mailboxes
            .filter(|it| it.relay != self.profile.relay)
            .map(|it| it.relay.clone())
            .collect();
        relays.dedup();
        relays
    }
}
