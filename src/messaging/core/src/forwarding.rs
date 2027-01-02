// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Passing messages on. See ADR-0047.

use crate::attachments::{Attachment, Wrap};
use crate::client::{Client, CommandError};
use crate::contact::{Contact, Message};
use crate::noted::Notes;
use crate::records::Part;
use alkanet_crypto_core::{Identity, Moment, Sessions};
use alkanet_envelope_core::{Body, EventId};
use alloc::boxed::Box;

/// To how many chats a message can be forwarded at once.
pub const MAX_FORWARDS: usize = 5;

/// Whether the person who sent a message also wrote it, as far as they say.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Origin {
    #[default]
    Written,
    Forwarded,
}

impl Message {
    /// Whether it can be passed on. What its author wants to disappear cannot, because the copy would stay.
    #[must_use]
    pub fn is_forwardable(&self) -> bool {
        let is_whole = self.attachment.as_ref().is_none_or(Attachment::is_whole);
        let may_stay = self.is_ours() || self.notes.ends_at == 0;
        let is_plain = !self.notes.is_once && self.notes.update.is_none();
        is_whole && may_stay && !self.notes.is_gone && is_plain
    }

    #[must_use]
    pub fn is_forwarded(&self) -> bool {
        self.notes.origin == Origin::Forwarded
    }
}

/// Whether the bytes are those of the picture or recording, as far as we can tell, or there is neither.
fn fits(attachment: Option<&Attachment>, bytes: Option<&[u8]>) -> bool {
    match (attachment, bytes) {
        (None, None) => true,
        (Some(attachment), Some(bytes)) => {
            Attachment::whole(attachment.media(), bytes).as_ref() == Some(attachment)
        }
        _ => false,
    }
}

impl Contact {
    /// Whether both sides agreed to write to each other.
    pub(crate) const fn check_agreed(&self) -> Result<(), CommandError> {
        if self.request.is_some() {
            Err(CommandError::NotAllowed)
        } else if self.asked {
            Err(CommandError::NotAccepted)
        } else {
            Ok(())
        }
    }
}

impl<S: Sessions> Client<S> {
    /// Sends a message to other chats. They learn that we did not write it, and not who did. Either all of them get
    /// it or none. A picture or a recording needs its bytes, which [`Client::reading`] says where to read.
    ///
    /// # Errors
    /// If it cannot be forwarded, or the bytes do not fit it, or for nobody or more than [`MAX_FORWARDS`], or for
    /// the reasons of [`Client::write`].
    pub fn forward(
        &mut self,
        (from, of): (Identity, EventId),
        to: &[Identity],
        bytes: Option<&[u8]>,
        mut moment: Moment<'_>,
    ) -> Result<(), CommandError> {
        if !(1..=MAX_FORWARDS).contains(&to.len()) {
            return Err(CommandError::NotPossible);
        }
        for with in to {
            self.check_open(*with)?;
            let contact = self.contacts.get(with);
            contact
                .ok_or(CommandError::UnknownContact)?
                .check_agreed()?;
        }
        let contact = self.contacts.get_mut(&from);
        let contact = contact.ok_or(CommandError::UnknownContact)?;
        let (_, message) = contact.find(of).ok_or(CommandError::NotPossible)?;
        if !message.is_forwardable() || !fits(message.attachment.as_ref(), bytes) {
            return Err(CommandError::NotPossible);
        }
        let message = message.clone();
        for with in to {
            self.pass_on(*with, (&message, bytes), moment.again())?;
        }
        Ok(())
    }

    fn pass_on(
        &mut self,
        to: Identity,
        (message, bytes): (&Message, Option<&[u8]>),
        moment: Moment<'_>,
    ) -> Result<EventId, CommandError> {
        // What we wrote ourselves is ours in every chat.
        let origin = if message.is_ours() {
            message.notes.origin
        } else {
            Origin::Forwarded
        };
        let is_forwarded = origin == Origin::Forwarded;
        if let (Some(attachment), Some(bytes)) = (&message.attachment, bytes) {
            let wrap = if is_forwarded {
                Wrap::Forwarded
            } else {
                Wrap::Nothing
            };
            return self.send_attachment(to, (attachment.media(), bytes), wrap, moment);
        }
        let body = Body::Text(message.text.clone());
        let body = if is_forwarded {
            Body::Forwarded(Box::new(body))
        } else {
            body
        };
        let notes = Notes {
            origin,
            ..Notes::default()
        };
        self.say(to, body, (&message.text, notes), moment)
    }

    pub(crate) fn mark_forwarded(&mut self, from: Identity, of: EventId) {
        let contact = self.contacts.get_mut(&from);
        let found = contact.and_then(|contact| contact.find(of));
        if let Some((position, message)) = found.filter(|(_, message)| !message.is_ours()) {
            message.notes.origin = Origin::Forwarded;
            self.unsaved.mark(Part::Notes(from, position));
        }
    }
}
