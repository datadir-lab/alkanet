// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Contacts introduce two of their contacts to each other. See ADR-0037.
//!
//! The first person has to agree before the second one is asked. The invite of the first goes through the hands of
//! whoever introduces them, who could use it. This is why such a contact is not checked.

use crate::client::{Client, CommandError};
use crate::contact::Contact;
use crate::inviting::Names;
use crate::names::tidy;
use crate::records::Part;
use crate::who::Standing;
use alkanet_crypto_core::{Identity, Moment, Sessions};
use alkanet_envelope_core::{Body, FormatError, Reader, Writer};
use alkanet_identity_core::Invite;
use alloc::string::String;

/// How many suggestions of one contact can wait. More are ignored, so that nobody can fill the screen.
const MOST: usize = 4;

/// Someone whom a contact wants us to meet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    pub number: [u8; 16],
    /// What our contact calls them. It proves nothing.
    pub name: String,
    /// From the other person. Empty if we are asked first.
    pub invite: String,
}

impl Suggestion {
    /// Whether the other person has agreed already. We can tell them our name then.
    #[must_use]
    pub const fn is_agreed(&self) -> bool {
        !self.invite.is_empty()
    }
}

/// What we do as soon as someone agrees.
#[derive(Clone, Debug)]
pub struct Promise {
    number: [u8; 16],
    /// Who is asked next.
    to: Identity,
    /// What we tell them about who agreed.
    name: String,
}

impl<S: Sessions> Client<S> {
    /// Introduces two contacts, with the name that the other one is told for each. The first one is asked first.
    /// We only learn whether the first one agrees.
    ///
    /// # Errors
    /// If they are not two different contacts whose accounts we know.
    pub fn introduce(
        &mut self,
        [first, second]: [(Identity, &str); 2],
        mut moment: Moment<'_>,
    ) -> Result<(), CommandError> {
        if first.0 == second.0 {
            return Err(CommandError::AlreadyKnown);
        }
        for (with, _) in [first, second] {
            self.can_introduce(with)?;
        }
        let number = moment.bytes();
        let suggestion = Body::Suggest {
            number,
            name: tidy(second.1),
            invite: String::new(),
        };
        self.send(first.0, suggestion, &mut moment)?;
        if let Some(contact) = self.contacts.get_mut(&first.0) {
            contact.promises.push(Promise {
                number,
                to: second.0,
                name: tidy(first.1),
            });
            let old = contact.promises.len().saturating_sub(MOST);
            contact.promises.drain(..old);
        }
        self.unsaved.mark(Part::Contact(first.0));
        Ok(())
    }

    fn can_introduce(&self, with: Identity) -> Result<(), CommandError> {
        let contact = self.contacts.get(&with);
        match contact.ok_or(CommandError::UnknownContact)?.standing(with) {
            Standing::Confirmed => Ok(()),
            Standing::Requested => Err(CommandError::NotAllowed),
            Standing::Unconfirmed => Err(CommandError::Unconfirmed),
            Standing::Blocked => Err(CommandError::Blocked),
        }
    }

    /// Agrees to meet someone. If they have agreed already, they get a request from us, and their identity is
    /// returned. Otherwise they are asked now, and can send us a request later.
    ///
    /// # Errors
    /// If there is no such suggestion, or its invite does not work.
    pub fn meet(
        &mut self,
        (friend, number): (Identity, [u8; 16]),
        names: Names<'_>,
        mut moment: Moment<'_>,
    ) -> Result<Option<Identity>, CommandError> {
        self.can_introduce(friend)?;
        let contact = self.contacts.get(&friend);
        let mut all = contact.into_iter().flat_map(|contact| &contact.suggestions);
        let suggestion = all.find(|suggestion| suggestion.number == number);
        let suggestion = suggestion.ok_or(CommandError::UnknownInvite)?;
        let met = if suggestion.is_agreed() {
            let invite = Invite::from_text(&suggestion.invite);
            let invite = invite.map_err(|_| CommandError::BadInvite)?;
            let with = self.accept(&invite, names, moment)?;
            if let Some(contact) = self.contacts.get_mut(&with) {
                contact.introduced_by = Some(friend);
            }
            Some(with)
        } else {
            let invite = self.invite_through(Some(friend), names.theirs, moment.again())?;
            let invite = invite.to_text();
            self.send(friend, Body::Agree { number, invite }, &mut moment)?;
            None
        };
        self.ignore(friend, number);
        Ok(met)
    }

    /// Removes a suggestion. Nobody is told.
    pub fn ignore(&mut self, friend: Identity, number: [u8; 16]) {
        if let Some(contact) = self.contacts.get_mut(&friend) {
            let suggestions = &mut contact.suggestions;
            suggestions.retain(|suggestion| suggestion.number != number);
            self.unsaved.mark(Part::Contact(friend));
        }
    }

    pub(crate) fn suggested(
        &mut self,
        from: Identity,
        number: [u8; 16],
        name: &str,
        invite: String,
    ) {
        let contact = self.contacts.get_mut(&from);
        let Some(contact) = contact.filter(|contact| contact.suggestions.len() < MOST) else {
            return;
        };
        let mut known = contact.suggestions.iter();
        if known.all(|suggestion| suggestion.number != number) {
            contact.suggestions.push(Suggestion {
                number,
                name: tidy(name),
                invite,
            });
            self.unsaved.mark(Part::Contact(from));
        }
    }

    /// Someone agreed, so their invite goes to the other person. It has to be their own, because we say that it is.
    pub(crate) fn agreed(
        &mut self,
        from: Identity,
        number: [u8; 16],
        invite: &str,
        moment: &mut Moment<'_>,
    ) {
        let Some(contact) = self.contacts.get_mut(&from) else {
            return;
        };
        let mut promises = contact.promises.iter();
        let Some(place) = promises.position(|promise| promise.number == number) else {
            return;
        };
        let is_theirs = Invite::from_text(invite).is_ok_and(|invite| {
            let device = self.sessions.owner(&invite.keys);
            device.is_ok_and(|device| device == from)
                && contact.who.account() == Some(&invite.account)
        });
        if !is_theirs {
            self.unreadable(Some(from));
            return;
        }
        let promise = contact.promises.remove(place);
        self.unsaved.mark(Part::Contact(from));
        if self.can_introduce(promise.to).is_err() {
            return;
        }
        let suggestion = Body::Suggest {
            number: moment.bytes(),
            name: promise.name,
            invite: invite.into(),
        };
        // It is small enough, and we checked the contact. Nothing else can go wrong for them.
        let _ = self.send(promise.to, suggestion, moment);
    }
}

pub fn write_introducer(introducer: Option<Identity>, writer: Writer) -> Writer {
    match introducer {
        None => writer.byte(0),
        Some(identity) => writer.byte(1).fixed(&identity.0),
    }
}

/// `None` also for everyone from before there were introductions.
pub fn read_introducer(value: &mut Reader<'_>) -> Result<Option<Identity>, FormatError> {
    if value.is_empty() || value.byte()? == 0 {
        return Ok(None);
    }
    value.fixed().map(|identity| Some(Identity(identity)))
}

impl Contact {
    pub(crate) fn write_introductions(&self, writer: Writer) -> Writer {
        let mut writer = write_introducer(self.introduced_by, writer);
        writer = writer.number(self.suggestions.len() as u64);
        for suggestion in &self.suggestions {
            writer = writer
                .fixed(&suggestion.number)
                .sized(suggestion.name.as_bytes())
                .sized(suggestion.invite.as_bytes());
        }
        writer = writer.number(self.promises.len() as u64);
        for promise in &self.promises {
            writer = writer
                .fixed(&promise.number)
                .fixed(&promise.to.0)
                .sized(promise.name.as_bytes());
        }
        writer
    }

    pub(crate) fn read_introductions(&mut self, value: &mut Reader<'_>) -> Result<(), FormatError> {
        if value.is_empty() {
            return Ok(());
        }
        self.introduced_by = read_introducer(value)?;
        for _ in 0..value.number()? {
            self.suggestions.push(Suggestion {
                number: value.fixed()?,
                name: value.text()?,
                invite: value.text()?,
            });
        }
        for _ in 0..value.number()? {
            self.promises.push(Promise {
                number: value.fixed()?,
                to: Identity(value.fixed()?),
                name: value.text()?,
            });
        }
        Ok(())
    }
}
