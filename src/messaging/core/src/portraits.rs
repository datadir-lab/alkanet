// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Choosing who gets our picture, and keeping the pictures of others. See ADR-0056.

use crate::client::{Client, CommandError};
use crate::contact::Contact;
use crate::pieces::Reading;
use crate::records::Part;
use crate::who::Standing;
use alkanet_crypto_core::{Identity, Moment, Sessions};
use alkanet_envelope_core::{Body, FormatError, Media, Reader, Writer};
use alkanet_pictures_core::is_portrait;
use alloc::sync::Arc;
use alloc::vec::Vec;

/// Which of our pictures a contact has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Given {
    /// They became a contact before we kept track of it.
    Unknown,
    /// We gave them none, or took it back.
    Nothing,
    /// The version that we gave them, see [`Client::picture_version`].
    Picture(u64),
}

/// Our own picture. Each account has its own (ADR-0038).
#[derive(Clone, Debug, Default)]
pub(crate) struct Portrait {
    /// Counts the pictures that we chose.
    pub(crate) version: u64,
    pub(crate) picture: Option<Arc<[u8]>>,
}

impl Portrait {
    pub(crate) fn write(&self, writer: Writer) -> Writer {
        let picture = self.picture.as_deref().unwrap_or_default();
        writer.number(self.version).sized(picture)
    }

    /// Profiles from before there were pictures have none.
    pub(crate) fn read(value: &mut Reader<'_>) -> Result<Self, FormatError> {
        if value.is_empty() {
            return Ok(Self::default());
        }
        let version = value.number()?;
        let picture = value.sized()?;
        let picture = (!picture.is_empty()).then(|| Arc::from(picture));
        Ok(Self { version, picture })
    }
}

impl<S: Sessions> Client<S> {
    /// Changes our own picture, made by the program that cleans pictures. Nobody is told, see
    /// [`Client::give_picture`].
    ///
    /// # Errors
    /// If it is not a picture as that program makes it.
    pub fn set_picture(&mut self, picture: Option<Vec<u8>>) -> Result<(), CommandError> {
        if picture
            .as_deref()
            .is_some_and(|picture| !is_portrait(picture))
        {
            return Err(CommandError::NotPossible);
        }
        self.portrait.version += 1;
        self.portrait.picture = picture.map(Arc::from);
        self.unsaved.mark(Part::Profile);
        Ok(())
    }

    #[must_use]
    pub fn picture(&self) -> Option<&[u8]> {
        self.portrait.picture.as_deref()
    }

    /// Changes whenever we choose another picture.
    #[must_use]
    pub const fn picture_version(&self) -> u64 {
        self.portrait.version
    }

    /// Gives our picture to one contact.
    ///
    /// # Errors
    /// If we have none, there is no such contact, or we have not agreed to have them.
    pub fn give_picture(&mut self, with: Identity, moment: Moment<'_>) -> Result<(), CommandError> {
        let picture = self
            .portrait
            .picture
            .clone()
            .ok_or(CommandError::NotPossible)?;
        let version = self.portrait.version;
        self.send_portrait(with, picture.to_vec(), Given::Picture(version), moment)
    }

    /// Asks one contact's app to forget our picture. The person may have kept a copy.
    ///
    /// # Errors
    /// If there is no such contact, or we have not agreed to have them.
    pub fn take_picture_back(
        &mut self,
        with: Identity,
        moment: Moment<'_>,
    ) -> Result<(), CommandError> {
        self.send_portrait(with, Vec::new(), Given::Nothing, moment)
    }

    fn send_portrait(
        &mut self,
        with: Identity,
        picture: Vec<u8>,
        given: Given,
        mut moment: Moment<'_>,
    ) -> Result<(), CommandError> {
        self.check_open(with)?;
        self.send(with, Body::Portrait(picture), &mut moment)?;
        if let Some(contact) = self.contacts.get_mut(&with) {
            contact.given_picture = given;
            self.unsaved.mark(Part::Contact(with));
        }
        Ok(())
    }

    /// Where to read the picture of a contact. Apps decode it in the program that decodes pictures, never here.
    #[must_use]
    pub fn picture_of(&self, with: Identity) -> Option<Reading> {
        self.contacts.get(&with)?.portrait?;
        let part = Part::Portrait(with);
        let unsaved = self.unsaved.piece(part).cloned();
        Some(Reading::new(
            Media::Picture,
            [(part.place(), unsaved)].into(),
        ))
    }

    /// Only accepted contacts can give us a picture, and only one that we could have made. A late message does not
    /// bring back one that was taken back.
    pub(crate) fn portrait_arrived(&mut self, from: Identity, picture: Vec<u8>, at: u64) {
        let Some(contact) = self.contacts.get_mut(&from) else {
            return;
        };
        let accepted = contact.request.is_none() && contact.standing(from) != Standing::Blocked;
        let fits = picture.is_empty() || is_portrait(&picture);
        if !accepted || !fits || contact.portrait_at > at {
            return;
        }
        contact.portrait_at = at;
        contact.portrait = (!picture.is_empty()).then_some(at);
        self.unsaved.mark(Part::Contact(from));
        if picture.is_empty() {
            self.unsaved.erase(Part::Portrait(from));
        } else {
            self.unsaved.keep(Part::Portrait(from), Arc::from(picture));
        }
    }
}

impl Contact {
    pub(crate) fn write_portraits(&self, writer: Writer) -> Writer {
        let (known, version) = match self.given_picture {
            Given::Unknown => (0, 0),
            Given::Nothing => (1, 0),
            Given::Picture(version) => (2, version),
        };
        let writer = writer.byte(known).number(version).number(self.portrait_at);
        writer.byte(self.portrait.is_some().into())
    }

    /// Contacts from before there were pictures read as unknown.
    pub(crate) fn read_portraits(&mut self, value: &mut Reader<'_>) -> Result<(), FormatError> {
        if value.is_empty() {
            self.given_picture = Given::Unknown;
            return Ok(());
        }
        let (known, version) = (value.byte()?, value.number()?);
        self.given_picture = match known {
            0 => Given::Unknown,
            1 => Given::Nothing,
            2 => Given::Picture(version),
            _ => return Err(FormatError::Invalid),
        };
        self.portrait_at = value.number()?;
        self.portrait = (value.byte()? == 1).then_some(self.portrait_at);
        Ok(())
    }
}
