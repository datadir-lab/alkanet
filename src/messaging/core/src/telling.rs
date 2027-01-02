// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Choosing who knows our name. See ADR-0036.

use crate::client::{Client, CommandError};
use crate::contact::Contact;
use crate::names::tidy;
use crate::records::Part;
use crate::versions::Kind;
use crate::who::Standing;
use alkanet_crypto_core::{Identity, Moment, Sessions};
use alkanet_envelope_core::{Body, FormatError, Reader, Writer};

impl<S: Sessions> Client<S> {
    /// Changes our own name on this device. Nobody is told, see [`Client::tell_name`].
    pub fn rename(&mut self, name: &str) {
        self.profile.name = tidy(name);
        self.unsaved.mark(Part::Profile);
    }

    /// Changes what we call someone. They never learn it.
    ///
    /// # Errors
    /// If there is no such contact.
    pub fn name_contact(&mut self, with: Identity, name: &str) -> Result<(), CommandError> {
        let contact = self.contacts.get_mut(&with);
        contact.ok_or(CommandError::UnknownContact)?.name = tidy(name);
        self.changed(with, Kind::Name);
        Ok(())
    }

    /// Tells one contact what we are called. With an empty name, their app forgets the last one, but the person
    /// may still know it.
    ///
    /// # Errors
    /// If there is no such contact, or we have not agreed to have them.
    pub fn tell_name(
        &mut self,
        with: Identity,
        name: &str,
        mut moment: Moment<'_>,
    ) -> Result<(), CommandError> {
        let contact = self.contacts.get(&with);
        if contact.is_some_and(|contact| contact.standing(with) == Standing::Blocked) {
            return Err(CommandError::Blocked);
        }
        let name = tidy(name);
        self.send(with, Body::Name(name.clone()), &mut moment)?;
        if let Some(contact) = self.contacts.get_mut(&with) {
            contact.told = Some(name);
            self.unsaved.mark(Part::Contact(with));
        }
        Ok(())
    }
}

impl Contact {
    /// Always has the same parts, so that others can follow.
    pub(crate) fn write_told(&self, writer: Writer) -> Writer {
        let told = self.told.as_deref();
        let writer = writer.byte(u8::from(told.is_some()));
        let writer = writer.sized(told.unwrap_or_default().as_bytes());
        writer.number(self.claimed_at)
    }

    pub(crate) fn read_told(&mut self, value: &mut Reader<'_>) -> Result<(), FormatError> {
        // Contacts from before we kept track of it.
        if value.is_empty() {
            self.told = None;
            return Ok(());
        }
        let is_known = value.byte()? == 1;
        let told = value.text()?;
        self.told = is_known.then_some(told);
        self.claimed_at = value.number()?;
        Ok(())
    }
}
