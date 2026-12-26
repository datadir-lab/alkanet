// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Brings a client back from what was saved.

use crate::client::{Client, Profile};
use crate::contact::{Contact, Destination, Message, Outgoing, State};
use crate::records::{self, Part, Records};
use crate::work::Mailbox;
use alkanet_crypto_core::{CryptoError, Identity, Sessions};
use alkanet_envelope_core::{Address, EventId, FormatError, Reader, Writer};
use alkanet_relays_core::Secret;
use alkanet_routes_core::Mode;

/// What was saved is damaged, or from a newer version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Damaged;

impl From<FormatError> for Damaged {
    fn from(_: FormatError) -> Self {
        Self
    }
}

impl From<CryptoError> for Damaged {
    fn from(_: CryptoError) -> Self {
        Self
    }
}

impl<S: Sessions> Client<S> {
    /// The client that was saved, or `None` if there is none yet.
    ///
    /// # Errors
    /// If anything is missing or damaged. Continuing with a part of it could hide that messages are lost.
    pub fn restore(saved: &Records) -> Result<Option<Self>, Damaged> {
        if saved.is_empty() {
            return Ok(None);
        }
        let get = |part: Part| saved.get(&part.place()).ok_or(Damaged);
        let (profile, mode) = Profile::read(records::read(get(Part::Profile)?)?)?;
        let mut keys = records::read(get(Part::Keys)?)?;
        let sessions = S::restore(keys.sized()?)?;
        keys.end()?;
        let mut client = Self::new(sessions, profile, mode);
        for (place, value) in saved {
            client.add(Part::at(place)?, records::read(value)?)?;
        }
        client.saved();
        Ok(Some(client))
    }

    fn add(&mut self, part: Part, mut value: Reader<'_>) -> Result<(), Damaged> {
        match part {
            Part::Profile | Part::Keys => return Ok(()),
            Part::Contact(chat) => {
                self.contacts.insert(chat, Contact::read(&mut value)?);
            }
            Part::Session(chat) => self.sessions.restore_session(chat, value.sized()?)?,
            Part::Mailbox(owner, address) => {
                let secret = Secret(value.fixed()?);
                self.mailboxes.push(Mailbox::new(address, secret, owner));
            }
            Part::Message(chat, position) => {
                let message = Message::read(&mut value)?;
                self.known(chat)?.add(position, message)?;
            }
            Part::Outgoing(chat, number) => {
                let (sealed, mode) = Outgoing::read(number, &mut value)?;
                self.known(chat)?.outbox.push(sealed, mode);
            }
        }
        Ok(value.end()?)
    }

    fn known(&mut self, chat: Identity) -> Result<&mut Contact, Damaged> {
        self.contacts.get_mut(&chat).ok_or(Damaged)
    }
}

impl Profile {
    pub(crate) fn write(&self, mode: Mode) -> Writer {
        records::write()
            .byte(records::mode_number(mode))
            .sized(self.name.as_bytes())
            .sized(self.relay.as_bytes())
    }

    fn read(mut value: Reader<'_>) -> Result<(Self, Mode), FormatError> {
        let mode = records::read_mode(&mut value)?;
        let profile = Self {
            name: value.text()?,
            relay: value.text()?,
        };
        value.end()?;
        Ok((profile, mode))
    }
}

impl Contact {
    pub(crate) fn write(&self) -> Writer {
        records::write()
            .byte(records::mode_number(self.mode))
            .number(self.unreadable.into())
            .fixed(&self.destination.address.0)
            .sized(self.destination.relay.as_bytes())
            .sized(self.name.as_bytes())
    }

    fn read(value: &mut Reader<'_>) -> Result<Self, FormatError> {
        let mode = records::read_mode(value)?;
        let unreadable = u32::try_from(value.number()?).map_err(|_| FormatError::Invalid)?;
        let destination = Destination {
            address: Address(value.fixed()?),
            relay: value.text()?,
        };
        let mut contact = Self::new(value.text()?, mode, destination);
        contact.unreadable = unreadable;
        Ok(contact)
    }

    /// Adds a saved message. A gap means that one is lost.
    fn add(&mut self, position: u64, message: Message) -> Result<(), Damaged> {
        if usize::try_from(position) != Ok(self.messages.len()) {
            return Err(Damaged);
        }
        if message.state == State::Received {
            self.seen.insert(message.id);
        }
        self.messages.push(message);
        Ok(())
    }
}

impl Message {
    pub(crate) fn write(&self) -> Writer {
        records::write()
            .fixed(&self.id.0)
            .number(self.at)
            .byte(records::state_number(self.state))
            .sized(self.text.as_bytes())
    }

    fn read(value: &mut Reader<'_>) -> Result<Self, FormatError> {
        Ok(Self {
            id: EventId(value.fixed()?),
            at: value.number()?,
            state: records::read_state(value)?,
            text: value.text()?,
        })
    }
}

impl Outgoing {
    pub(crate) fn write(&self, mode: Mode) -> Writer {
        records::write()
            .byte(records::mode_number(mode))
            .fixed(&self.id.0)
            .sized(&self.envelope)
    }

    fn read(number: u64, value: &mut Reader<'_>) -> Result<(Self, Mode), FormatError> {
        let mode = records::read_mode(value)?;
        let sealed = Self {
            number,
            id: EventId(value.fixed()?),
            envelope: value.sized()?.to_vec(),
        };
        Ok((sealed, mode))
    }
}
