// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Brings a client back from what was saved.

use crate::attachments::Attachment;
use crate::checking::Check;
use crate::client::{Client, Profile};
use crate::contact::{Contact, Destination, Message, Outgoing, State};
use crate::habits::Habits;
use crate::listing::Listing;
use crate::mailbox::{Mailbox, Offer};
use crate::noted::Notes;
use crate::receipts::Receipts;
use crate::records::{self, Part, Records};
use crate::searching::Search;
use crate::who::{NOBODY, Who};
use alkanet_crypto_core::{CryptoError, Identity, Moment, PublicKey, Sessions};
use alkanet_envelope_core::{Address, EventId, FormatError, Reader, Writer};
use alkanet_identity_core::{Own, SavedAccount};
use alkanet_relays_core::Secret;
use alkanet_routes_core::Mode;
use alloc::vec::Vec;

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
    /// The client that was saved, or `None` if there is none yet. If it was saved before there were accounts,
    /// it gets one now, and shows it to its contacts.
    ///
    /// # Errors
    /// If anything is missing or damaged. Continuing with a part of it could hide that messages are lost.
    pub fn restore(saved: &Records, mut moment: Moment<'_>) -> Result<Option<Self>, Damaged> {
        if saved.is_empty() {
            return Ok(None);
        }
        let get = |part: Part| saved.get(&part.place()).ok_or(Damaged);
        let (profile, mode, account, (is_public, habits)) =
            Profile::read(records::read(get(Part::Profile)?)?)?;
        let mut keys = records::read(get(Part::Keys)?)?;
        let sessions = S::restore(keys.sized()?)?;
        keys.end()?;
        let own = match &account {
            Some(account) => own(
                account,
                [get(Part::Account)?, get(Part::Recovery)?],
                &sessions,
            )?,
            None => Own::create(&sessions, moment.again()),
        };
        let mut client = Self::with(sessions, own, profile, mode);
        client.is_public = is_public;
        client.habits = habits;
        for (place, value) in saved {
            match Part::at(place)? {
                // The store keeps its bytes (ADR-0054). Many stores do not even return them.
                Part::Piece(chat, position, number) => client.add_piece(chat, position, number)?,
                part => client.add(part, records::read(value)?)?,
            }
        }
        for contact in client.contacts.values_mut() {
            contact.read = contact.read.min(contact.messages.len());
        }
        if account.is_some() {
            client.saved();
        } else {
            client.show_new_account(&mut moment)?;
        }
        Ok(Some(client))
    }

    fn show_new_account(&mut self, moment: &mut Moment<'_>) -> Result<(), Damaged> {
        let contacts: Vec<Identity> = self.contacts.keys().copied().collect();
        for contact in contacts {
            self.unsaved.mark(Part::Contact(contact));
            let shown = self.show_account(contact, &NOBODY, &[], moment);
            shown.map_err(|_| Damaged)?;
        }
        Ok(())
    }

    fn add(&mut self, part: Part, mut value: Reader<'_>) -> Result<(), Damaged> {
        match part {
            Part::Profile | Part::Keys | Part::Account | Part::Recovery => return Ok(()),
            Part::Contact(chat) => {
                self.contacts.insert(chat, Contact::read(&mut value)?);
            }
            Part::Session(chat) => self.sessions.restore_session(chat, value.sized()?)?,
            Part::Mailbox(owner, address) => {
                let secret = Secret(value.fixed()?);
                let offer = match owner {
                    Some(_) => None,
                    None => Some(Offer::read(&mut value)?),
                };
                let mailbox = Mailbox::new(address, secret, owner, offer);
                self.mailboxes.push(mailbox);
            }
            Part::Public(address) => {
                let secret = Secret(value.fixed()?);
                let mut mailbox = Mailbox::new(address, secret, None, None);
                mailbox.listing = Some(Listing::read(&mut value)?);
                self.mailboxes.push(mailbox);
            }
            Part::Search(_) => self.searches.push(Search::read(&mut value)?),
            Part::Message(chat, position) => {
                let message = Message::read(&mut value)?;
                self.known(chat)?.add(position, message)?;
            }
            Part::Outgoing(chat, number) => {
                let (sealed, mode) = Outgoing::read(number, &mut value)?;
                self.known(chat)?.outbox.push(sealed, mode);
            }
            Part::Notes(chat, position) => {
                self.known(chat)?.restore_notes(position, &mut value)?;
            }
            Part::Piece(chat, position, number) => self.add_piece(chat, position, number)?,
        }
        Ok(value.end()?)
    }

    fn add_piece(&mut self, chat: Identity, position: u64, number: u8) -> Result<(), Damaged> {
        let position = usize::try_from(position).map_err(|_| Damaged)?;
        let message = self.known(chat)?.messages.get_mut(position);
        let picture = message.and_then(|message| message.attachment.as_mut());
        Ok(picture.ok_or(Damaged)?.add(number)?)
    }

    fn known(&mut self, chat: Identity) -> Result<&mut Contact, Damaged> {
        self.contacts.get_mut(&chat).ok_or(Damaged)
    }
}

/// Our own account, which has to be the one that the profile names.
fn own<S: Sessions>(
    account: &PublicKey,
    [rest, recovery]: [&Vec<u8>; 2],
    sessions: &S,
) -> Result<Own<S::Key>, Damaged> {
    let (mut rest, mut recovery) = (records::read(rest)?, records::read(recovery)?);
    let saved = SavedAccount {
        main: rest.sized()?,
        proof: rest.sized()?,
        recovery: recovery.sized()?,
    };
    rest.end()?;
    recovery.end()?;
    let own = Own::restore(&saved, sessions.identity())?;
    if own.id() == account {
        Ok(own)
    } else {
        Err(Damaged)
    }
}

/// The profile, and what is saved with it.
type Saved = (Profile, Mode, Option<PublicKey>, (bool, Habits));

impl Profile {
    pub(crate) fn write(&self, mode: Mode, account: &PublicKey) -> Writer {
        records::write()
            .byte(records::mode_number(mode))
            .sized(self.name.as_bytes())
            .sized(self.relay.as_bytes())
            .sized(&account.0)
    }

    /// The account is missing if this was saved before there were any. The last part tells whether it is for a
    /// public address.
    fn read(mut value: Reader<'_>) -> Result<Saved, FormatError> {
        let mode = records::read_mode(&mut value)?;
        let profile = Self {
            name: value.text()?,
            relay: value.text()?,
        };
        if value.is_empty() {
            return Ok((profile, mode, None, (false, Habits::default())));
        }
        let account = PublicKey(value.sized()?.to_vec());
        let is_public = !value.is_empty() && value.byte()? == 1;
        let habits = if value.is_empty() { 0 } else { value.byte()? };
        value.end()?;
        let device = (is_public, Habits::from_number(habits)?);
        Ok((profile, mode, Some(account), device))
    }
}

impl Contact {
    pub(crate) fn write(&self) -> Writer {
        let writer = records::write()
            .byte(records::mode_number(self.mode))
            .number(self.unreadable.into())
            .fixed(&self.destination.address.0)
            .sized(self.destination.relay.as_bytes())
            .sized(self.name.as_bytes());
        let writer = self.who.write(writer).sized(self.claimed.as_bytes());
        let writer = writer.sized(self.request.as_deref().unwrap_or_default());
        let writer = self.receipts.write(Check::write(self.check, writer));
        let writer = self.write_introductions(self.write_told(writer));
        self.write_ours(writer)
    }

    fn read(value: &mut Reader<'_>) -> Result<Self, FormatError> {
        let mode = records::read_mode(value)?;
        let unreadable = u32::try_from(value.number()?).map_err(|_| FormatError::Invalid)?;
        let destination = Destination {
            address: Address(value.fixed()?),
            relay: value.text()?,
        };
        let name = value.text()?;
        let mut contact = Self::new(name, mode, destination, Who::read(value)?);
        contact.unreadable = unreadable;
        // Everyone who was saved before people had to agree is a contact.
        if !value.is_empty() {
            contact.claimed = value.text()?;
            let keys = value.sized()?.to_vec();
            contact.request = Some(keys).filter(|keys| !keys.is_empty());
        }
        if !value.is_empty() {
            contact.check = Check::read(value)?;
        }
        if !value.is_empty() {
            contact.receipts = Receipts::read(value)?;
        }
        contact.read_told(value)?;
        contact.read_introductions(value)?;
        contact.read_ours(value)?;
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
        let writer = records::write()
            .fixed(&self.id.0)
            .number(self.at)
            .byte(records::state_number(self.state))
            .sized(self.text.as_bytes());
        Attachment::write(self.attachment.as_ref(), writer)
    }

    fn read(value: &mut Reader<'_>) -> Result<Self, FormatError> {
        Ok(Self {
            id: EventId(value.fixed()?),
            at: value.number()?,
            state: records::read_state(value)?,
            text: value.text()?,
            attachment: Attachment::read(value)?,
            notes: Notes::default(),
        })
    }
}

impl Outgoing {
    pub(crate) fn write(&self, mode: Mode) -> Writer {
        records::write()
            .byte(records::mode_number(mode))
            .fixed(&self.id.0)
            .sized(&self.envelope)
            .fixed(&self.of.0)
    }

    fn read(number: u64, value: &mut Reader<'_>) -> Result<(Self, Mode), FormatError> {
        let mode = records::read_mode(value)?;
        let id = EventId(value.fixed()?);
        let envelope = value.sized()?.to_vec();
        // Before there were pictures, every event stood for itself.
        let of = if value.is_empty() {
            id
        } else {
            EventId(value.fixed()?)
        };
        let sealed = Self {
            number,
            id,
            of,
            envelope,
        };
        Ok((sealed, mode))
    }
}
