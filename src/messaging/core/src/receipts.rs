// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Telling people that their messages arrived, without telling them when we are there. See ADR-0032.

use crate::client::{Client, CommandError};
use crate::contact::Contact;
use crate::records::Part;
use crate::versions::Kind;
use crate::who::Standing;
use alkanet_crypto_core::{Identity, Moment, Sessions};
use alkanet_envelope_core::{Body, EventId, FormatError, Reader, Writer};
use alloc::vec::Vec;

/// Receipts wait at least this long, in milliseconds.
const PAUSE: u64 = 60_000;
/// And up to this much longer, by chance.
const LUCK: u64 = 240_000;
/// One event with this many IDs is as long as one with a single ID. Nine, since events carry a chain (ADR-0072).
const TOGETHER: usize = 9;

/// What we owe a contact.
#[derive(Debug)]
pub struct Receipts {
    pub allowed: bool,
    waiting: Vec<EventId>,
    /// When to tell them.
    at: u64,
}

impl Default for Receipts {
    fn default() -> Self {
        Self {
            allowed: true,
            waiting: Vec::new(),
            at: 0,
        }
    }
}

impl Receipts {
    fn is_due(&self, now: u64) -> bool {
        self.due_at().is_some_and(|at| at <= now)
    }

    /// When to tell them, if anything waits.
    pub(crate) fn due_at(&self) -> Option<u64> {
        (!self.waiting.is_empty()).then_some(self.at)
    }

    pub fn write(&self, writer: Writer) -> Writer {
        let writer = writer.byte(self.allowed.into()).number(self.at);
        let waiting = self.waiting.iter().flat_map(|id| id.0);
        writer.sized(&waiting.collect::<Vec<_>>())
    }

    pub fn read(value: &mut Reader<'_>) -> Result<Self, FormatError> {
        let allowed = match value.byte()? {
            0 => false,
            1 => true,
            _ => return Err(FormatError::Invalid),
        };
        let at = value.number()?;
        let mut ids = Reader::new(value.sized()?);
        let mut waiting = Vec::new();
        while !ids.is_empty() {
            waiting.push(EventId(ids.fixed()?));
        }
        Ok(Self {
            allowed,
            waiting,
            at,
        })
    }
}

impl Contact {
    /// Whether this contact is told that messages arrived.
    #[must_use]
    pub const fn gets_receipts(&self) -> bool {
        self.receipts.allowed
    }
}

impl Receipts {
    /// Nothing waits, and they are told from now on, or not.
    pub(crate) fn allowing(allowed: bool) -> Self {
        Self {
            allowed,
            ..Self::default()
        }
    }
}

impl<S: Sessions> Client<S> {
    /// Chooses whether a contact is told that messages arrived. They are not told about this choice.
    ///
    /// # Errors
    /// If there is no such contact.
    pub fn set_receipts(&mut self, with: Identity, allowed: bool) -> Result<(), CommandError> {
        let contact = self.contacts.get_mut(&with);
        let contact = contact.ok_or(CommandError::UnknownContact)?;
        contact.receipts = Receipts::allowing(allowed);
        self.changed(with, Kind::Receipts);
        Ok(())
    }

    /// Remembers that a message arrived. Several are confirmed together.
    pub(crate) fn arrived(&mut self, from: Identity, id: EventId, moment: &mut Moment<'_>) {
        let Some(contact) = self.contacts.get_mut(&from) else {
            return;
        };
        if !contact.receipts.allowed {
            return;
        }
        if contact.receipts.waiting.is_empty() {
            let luck = u64::from(u32::from_be_bytes(moment.bytes()));
            contact.receipts.at = moment.now + PAUSE + luck * LUCK / u64::from(u32::MAX);
        }
        contact.receipts.waiting.push(id);
        self.unsaved.mark(Part::Contact(from));
    }

    pub(crate) fn send_due_receipts(&mut self, moment: &mut Moment<'_>) {
        let contacts = self.contacts.iter();
        let due = contacts.filter(|(_, contact)| contact.receipts.is_due(moment.now));
        let due: Vec<_> = due.map(|(with, _)| *with).collect();
        for with in due {
            self.send_receipts(with, moment);
        }
    }

    /// Sends what is waiting. Whenever we write ourselves, they see that we are there anyway.
    pub(crate) fn send_receipts(&mut self, with: Identity, moment: &mut Moment<'_>) {
        let Some(contact) = self.contacts.get_mut(&with) else {
            return;
        };
        let waiting = core::mem::take(&mut contact.receipts.waiting);
        if waiting.is_empty() {
            return;
        }
        self.unsaved.mark(Part::Contact(with));
        if self.contacts[&with].standing(with) == Standing::Blocked {
            return;
        }
        for ids in waiting.chunks(TOGETHER) {
            // If this fails, the author sees "sent" instead of "delivered".
            let _ = self.send(with, Body::Delivered(ids.to_vec()), moment);
        }
    }
}
