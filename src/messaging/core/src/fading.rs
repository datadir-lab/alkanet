// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Messages that disappear. See ADR-0045.

use crate::client::{Client, CommandError};
use crate::contact::{Contact, Message};
use crate::noted::Notes;
use crate::records::Part;
use alkanet_crypto_core::{Identity, Moment, Sessions};
use alkanet_envelope_core::{Body, EventId, FormatError, Life, Reader, Writer};
use alloc::boxed::Box;
use alloc::vec::Vec;

/// What both people wish for a chat.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wishes {
    pub ours: Option<Life>,
    pub theirs: Option<Life>,
    /// When they said so, by their clock.
    pub theirs_at: u64,
    /// When one of our devices said so, by its clock, and in which event. Saved with what our devices share.
    pub ours_at: u64,
    pub ours_event: [u8; 16],
}

impl Wishes {
    /// The shorter one. Nobody can make the messages of the other person stay longer.
    #[must_use]
    pub fn life(self) -> Option<Life> {
        [self.ours, self.theirs].into_iter().flatten().min()
    }

    /// Adds the time after which the other device has to delete it.
    pub(crate) fn shorten(self, body: Body) -> Body {
        match self.life() {
            Some(life) => Body::Brief {
                life,
                body: Box::new(body),
            },
            None => body,
        }
    }

    pub(crate) fn write(self, writer: Writer) -> Writer {
        let [ours, theirs] = [self.ours, self.theirs].map(Life::number);
        writer.byte(ours).byte(theirs).number(self.theirs_at)
    }

    pub(crate) fn read(value: &mut Reader<'_>) -> Result<Self, FormatError> {
        if value.is_empty() {
            return Ok(Self::default());
        }
        Ok(Self {
            ours: Life::read(value)?,
            theirs: Life::read(value)?,
            theirs_at: value.number()?,
            ..Self::default()
        })
    }
}

impl Message {
    /// Whether its time is over. It may still be there for a moment.
    #[must_use]
    pub const fn has_ended(&self, now: u64) -> bool {
        self.notes.ends_at != 0 && self.notes.ends_at <= now
    }

    /// When it is erased, if its time is limited and it is still there.
    pub(crate) const fn erased_at(&self) -> Option<u64> {
        match self.notes.ends_at {
            0 | 1 => None,
            at => Some(at),
        }
    }
}

impl Notes {
    /// Of a message that disappeared.
    fn ended() -> Self {
        Self {
            is_gone: true,
            ends_at: 1,
            ..Self::default()
        }
    }
}

impl Contact {
    /// What there is to show. Nothing says that a message disappeared.
    pub fn visible(&self, now: u64) -> impl Iterator<Item = &Message> {
        let messages = self.messages.iter();
        messages.filter(move |message| !message.has_ended(now))
    }

    /// When a message ends that we write now, or 0.
    pub(crate) fn end_of_ours(&self, now: u64) -> u64 {
        let life = self.wishes.life();
        life.map_or(0, |life| now.saturating_add(life.milliseconds()))
    }
}

impl<S: Sessions> Client<S> {
    /// Says how long new messages in a chat should stay. If both people want something else, the shorter time counts.
    ///
    /// # Errors
    /// If there is no such contact, or for the reasons of [`Client::write`].
    pub fn set_life(
        &mut self,
        with: Identity,
        life: Option<Life>,
        mut moment: Moment<'_>,
    ) -> Result<(), CommandError> {
        self.check_open(with)?;
        let event = self.send(with, Body::Timer(life), &mut moment)?;
        let contact = self.contacts.get_mut(&with);
        let wishes = &mut contact.ok_or(CommandError::UnknownContact)?.wishes;
        (wishes.ours, wishes.ours_at, wishes.ours_event) = (life, moment.now, event.0);
        self.unsaved.mark(Part::Contact(with));
        Ok(())
    }

    pub(crate) fn wished(&mut self, from: Identity, life: Option<Life>, at: u64) {
        let contact = self.contacts.get_mut(&from);
        // A late one does not replace a newer one.
        if let Some(contact) = contact.filter(|contact| contact.wishes.theirs_at <= at) {
            contact.wishes.theirs = life;
            contact.wishes.theirs_at = at;
            self.unsaved.mark(Part::Contact(from));
        }
    }

    /// The time starts now, because a message can be on its way for longer than it may stay.
    pub(crate) fn limit(&mut self, from: Identity, of: EventId, life: Life, now: u64) {
        let contact = self.contacts.get_mut(&from);
        let Some((position, message)) = contact.and_then(|contact| contact.find(of)) else {
            return;
        };
        // A later piece does not give the others more time.
        if !message.is_ours() && message.notes.ends_at == 0 {
            message.notes.ends_at = now.saturating_add(life.milliseconds());
            self.unsaved.mark(Part::Notes(from, position));
        }
    }

    /// Erases everything whose time is over, also what still waits to be sent.
    pub(crate) fn erase_ended(&mut self, now: u64) {
        let mut ended: Vec<(Identity, EventId)> = Vec::new();
        for (with, contact) in &self.contacts {
            let messages = contact.messages.iter();
            let ends = messages.filter(|one| one.erased_at().is_some_and(|at| at <= now));
            ended.extend(ends.map(|message| (*with, message.id)));
        }
        for (with, of) in ended {
            // It may be deleted already. Then only its place is left.
            let _ = self.delete_message(with, of);
            let contact = self.contacts.get_mut(&with);
            let messages = contact
                .into_iter()
                .flat_map(|contact| &mut contact.messages);
            let mut places = (0..).zip(messages);
            if let Some((position, message)) = places.find(|(_, message)| message.id == of) {
                // Its place stays, but not when it was written.
                (message.at, message.notes) = (0, Notes::ended());
                self.unsaved.mark(Part::Message(with, position));
                self.unsaved.mark(Part::Notes(with, position));
            }
        }
    }
}
