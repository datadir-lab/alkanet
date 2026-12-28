// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What is said about a message: answers, reactions, changes, and taking it back. See ADR-0043.

use crate::attachments::Attachment;
use crate::client::{Client, CommandError};
use crate::contact::{Contact, Message, State};
use crate::records::{self, Part};
use alkanet_crypto_core::{Identity, Moment, Sessions};
use alkanet_envelope_core::{About, Body, EventId, FormatError, MAX_REACTION, Reader, Writer};
use alloc::string::{String, ToString};
use alloc::vec::Vec;

/// How long our own messages can be changed, in milliseconds.
pub const CHANGEABLE: u64 = 15 * 60_000;

/// What was said about a message since it was written.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notes {
    /// The message that this one answers. It may be missing here.
    pub answers: Option<EventId>,
    /// Our reaction, or empty.
    pub ours: String,
    /// The reaction of the contact, or empty.
    pub theirs: String,
    /// When they reacted, by their clock.
    pub theirs_at: u64,
    /// When the author changed it last, by their clock. 0 if never.
    pub changed_at: u64,
    /// Whether we want to find it again. Nobody is told.
    pub is_starred: bool,
    /// When it disappears, by our clock. 0 if it stays.
    pub ends_at: u64,
    /// Whether it was taken back or deleted. Then nothing of it is left.
    pub is_gone: bool,
}

impl Notes {
    pub(crate) fn write(&self) -> Writer {
        let writer = records::write()
            .sized(self.ours.as_bytes())
            .sized(self.theirs.as_bytes())
            .number(self.theirs_at)
            .number(self.changed_at)
            .byte(self.signs());
        let writer = match self.ends_at {
            0 => writer,
            ends_at => writer.number(ends_at),
        };
        match self.answers {
            Some(answers) => writer.fixed(&answers.0),
            None => writer,
        }
    }

    fn signs(&self) -> u8 {
        let ends = self.ends_at != 0;
        let signs = [self.is_gone, self.is_starred, ends].map(u8::from);
        signs[0] | signs[1] << 1 | signs[2] << 2
    }

    pub(crate) fn read(value: &mut Reader<'_>) -> Result<Self, FormatError> {
        let (ours, theirs) = (value.text()?, value.text()?);
        let (theirs_at, changed_at) = (value.number()?, value.number()?);
        let is = value.byte()?;
        Ok(Self {
            ours,
            theirs,
            theirs_at,
            changed_at,
            is_gone: is & 1 != 0,
            is_starred: is & 2 != 0,
            ends_at: if is & 4 == 0 { 0 } else { value.number()? },
            answers: if value.is_empty() {
                None
            } else {
                Some(EventId(value.fixed()?))
            },
        })
    }
}

/// Whether this is one sign, and not a text that pretends to be a reaction.
fn is_sign(reaction: &str) -> bool {
    let is_text = |letter: char| {
        letter.is_alphanumeric()
            || letter.is_whitespace()
            || letter.is_control()
            || matches!(letter, '\u{200B}' | '\u{200E}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{206F}')
    };
    reaction.len() <= MAX_REACTION && !reaction.chars().any(is_text)
}

impl Message {
    /// Whether the person can still change it.
    #[must_use]
    pub fn is_changeable(&self, now: u64) -> bool {
        self.is_ours() && self.attachment.is_none() && now.saturating_sub(self.at) < CHANGEABLE
    }

    #[must_use]
    pub fn is_ours(&self) -> bool {
        self.state != State::Received && !self.notes.is_gone
    }

    /// Empties it, and returns which pieces were there.
    fn erase(&mut self) -> Vec<u8> {
        let pieces = self.attachment.take();
        let pieces = pieces.iter().flat_map(Attachment::numbers).collect();
        self.text = String::new();
        self.notes = Notes {
            is_gone: true,
            ..Notes::default()
        };
        pieces
    }
}

impl Contact {
    pub(crate) fn restore_notes(
        &mut self,
        position: u64,
        value: &mut Reader<'_>,
    ) -> Result<(), FormatError> {
        let position = usize::try_from(position).map_err(|_| FormatError::Invalid)?;
        let message = self.messages.get_mut(position);
        message.ok_or(FormatError::Invalid)?.notes = Notes::read(value)?;
        Ok(())
    }

    pub(crate) fn find(&mut self, id: EventId) -> Option<(u64, &mut Message)> {
        let mut messages = (0..).zip(&mut self.messages);
        messages.find(|(_, message)| message.id == id && !message.notes.is_gone)
    }
}

impl<S: Sessions> Client<S> {
    /// Answers one message.
    ///
    /// # Errors
    /// If that message is gone, or for the reasons of [`Client::write`].
    pub fn reply(
        &mut self,
        to: Identity,
        of: EventId,
        text: &str,
        moment: Moment<'_>,
    ) -> Result<EventId, CommandError> {
        self.noted(to, of)?;
        let body = Body::About {
            of,
            what: About::Reply(text.to_string()),
        };
        self.say(to, body, (text, Some(of)), moment)
    }

    /// Reacts to a message, instead of what we said to it before. Empty to take that back.
    ///
    /// # Errors
    /// If the message is gone, this is no sign, or the contact is blocked or has not accepted us.
    pub fn react(
        &mut self,
        with: Identity,
        of: EventId,
        sign: &str,
        mut moment: Moment<'_>,
    ) -> Result<(), CommandError> {
        if !is_sign(sign) {
            return Err(CommandError::NotPossible);
        }
        let (position, _) = self.noted(with, of)?;
        self.tell(with, of, About::Reaction(sign.to_string()), &mut moment)?;
        let (_, message) = self.noted(with, of)?;
        message.notes.ours = sign.to_string();
        self.unsaved.mark(Part::Notes(with, position));
        Ok(())
    }

    /// Changes the text of our own message.
    ///
    /// # Errors
    /// If it is not ours, too old, gone or no text, or for the reasons of [`Client::write`].
    pub fn change(
        &mut self,
        with: Identity,
        of: EventId,
        text: &str,
        mut moment: Moment<'_>,
    ) -> Result<(), CommandError> {
        let now = moment.now;
        let (position, message) = self.noted(with, of)?;
        if !message.is_changeable(now) || text.is_empty() {
            return Err(CommandError::NotPossible);
        }
        self.tell(with, of, About::Change(text.to_string()), &mut moment)?;
        let (_, message) = self.noted(with, of)?;
        (message.text, message.notes.changed_at) = (text.to_string(), now);
        self.unsaved.mark(Part::Message(with, position));
        self.unsaved.mark(Part::Notes(with, position));
        Ok(())
    }

    /// Deletes our own message here, and asks the other device to do the same. What was not sent yet stays here.
    ///
    /// # Errors
    /// If it is not ours or gone already, or the contact is blocked.
    pub fn take_back(
        &mut self,
        with: Identity,
        of: EventId,
        mut moment: Moment<'_>,
    ) -> Result<(), CommandError> {
        let (_, message) = self.noted(with, of)?;
        if !message.is_ours() {
            return Err(CommandError::NotPossible);
        }
        self.tell(with, of, About::TakenBack, &mut moment)?;
        self.delete_message(with, of)
    }

    /// Deletes a message only here. Nobody is told.
    ///
    /// # Errors
    /// If it is gone already.
    pub fn delete_message(&mut self, with: Identity, of: EventId) -> Result<(), CommandError> {
        let contact = self.contacts.get_mut(&with);
        let contact = contact.ok_or(CommandError::UnknownContact)?;
        let ours = contact.outbox.iter().filter(|(sealed, _)| sealed.of == of);
        for (sealed, _) in ours {
            self.unsaved.mark(Part::Outgoing(with, sealed.number));
        }
        contact.outbox.remove(|sealed| sealed.of == of);
        self.erase(with, of).ok_or(CommandError::NotPossible)
    }

    /// What a contact said about a message. Whoever is not its author can only react.
    pub(crate) fn note_arrived(&mut self, from: Identity, of: EventId, what: About, at: u64) {
        let contact = self.contacts.get_mut(&from);
        // It may be deleted here, which is nobody's business.
        let Some((position, message)) = contact.and_then(|contact| contact.find(of)) else {
            return;
        };
        let is_theirs = message.state == State::Received;
        match what {
            About::Reaction(sign) if is_sign(&sign) => {
                // A late one does not replace a newer one.
                if at >= message.notes.theirs_at {
                    (message.notes.theirs, message.notes.theirs_at) = (sign, at);
                }
            }
            About::Change(text)
                if is_theirs && message.attachment.is_none() && !text.is_empty() =>
            {
                if at >= message.notes.changed_at {
                    (message.text, message.notes.changed_at) = (text, at.max(1));
                }
            }
            About::TakenBack if is_theirs => {
                self.erase(from, of);
                return;
            }
            _ => return self.unreadable(Some(from)),
        }
        self.unsaved.mark(Part::Message(from, position));
        self.unsaved.mark(Part::Notes(from, position));
    }

    fn erase(&mut self, with: Identity, of: EventId) -> Option<()> {
        let (position, message) = self.contacts.get_mut(&with)?.find(of)?;
        for piece in message.erase() {
            self.unsaved.mark(Part::Piece(with, position, piece));
        }
        self.unsaved.mark(Part::Message(with, position));
        self.unsaved.mark(Part::Notes(with, position));
        Some(())
    }

    /// The message that something is about, if we may write to this contact.
    fn noted(&mut self, with: Identity, of: EventId) -> Result<(u64, &mut Message), CommandError> {
        self.check_open(with)?;
        let contact = self.contacts.get_mut(&with);
        let contact = contact.ok_or(CommandError::UnknownContact)?;
        contact.find(of).ok_or(CommandError::NotPossible)
    }

    fn tell(
        &mut self,
        with: Identity,
        of: EventId,
        what: About,
        moment: &mut Moment<'_>,
    ) -> Result<(), CommandError> {
        // A new text belongs to its message, so that both can be deleted before they are sent.
        let belongs = matches!(what, About::Change(_)).then_some(of);
        self.send_part(with, belongs, Body::About { of, what }, moment)?;
        Ok(())
    }
}
