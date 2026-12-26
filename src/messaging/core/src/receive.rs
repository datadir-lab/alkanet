// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Envelopes from our mailboxes.

use crate::client::Client;
use crate::contact::{Contact, Destination, Message, State};
use crate::records::Part;
use alkanet_crypto_core::{CryptoError, Identity, Moment, Sessions};
use alkanet_envelope_core::{Address, Body, Envelope, Event};
use alloc::string::String;

impl<S: Sessions> Client<S> {
    /// Handles an envelope. Whatever is wrong with it, it must not stop later ones from arriving.
    pub(crate) fn receive(&mut self, address: Address, envelope: &[u8], mut moment: Moment<'_>) {
        let mailbox = self
            .mailboxes
            .iter()
            .find(|mailbox| mailbox.address == address);
        let owner = mailbox.and_then(|mailbox| mailbox.owner);
        let opened = match Envelope::decode(envelope) {
            Ok(envelope) if envelope.to == address => {
                self.sessions.open(owner, &envelope.sealed, moment.again())
            }
            _ => Err(CryptoError::Invalid),
        };
        match opened {
            // It arrived before, and the relay did not hear that we have it.
            Err(CryptoError::Repeated) => {}
            Err(_) => self.unreadable(owner),
            Ok((from, event)) => {
                self.unsaved.mark(Part::Session(from));
                self.unsaved.mark(Part::Keys);
                match Event::decode(&event) {
                    Ok(event) => self.happened(address, from, event, &mut moment),
                    Err(_) => self.unreadable(owner),
                }
                if !self.contacts.contains_key(&from) {
                    // Whoever does not start with an introduction gets no second chance.
                    self.sessions.forget(from);
                }
            }
        }
    }

    fn unreadable(&mut self, owner: Option<Identity>) {
        if let Some(contact) = owner.and_then(|owner| self.contacts.get_mut(&owner)) {
            contact.unreadable += 1;
        }
        if let Some(owner) = owner {
            self.unsaved.mark(Part::Contact(owner));
        }
    }

    fn happened(
        &mut self,
        address: Address,
        from: Identity,
        event: Event,
        moment: &mut Moment<'_>,
    ) {
        if let Body::Hello {
            name,
            relay,
            reply_to,
        } = event.body
        {
            let destination = Destination {
                relay,
                address: reply_to,
            };
            self.introduced(address, from, name, destination);
            return;
        }
        let Some(contact) = self.contacts.get_mut(&from) else {
            return;
        };
        if !contact.seen.insert(event.id) {
            return;
        }
        let text = match event.body {
            Body::Delivered(id) => {
                if let Some(position) = contact.advance(id, State::Delivered) {
                    self.unsaved.mark(Part::Message(from, position));
                }
                return;
            }
            Body::Text(text) | Body::Unknown { fallback: text } => text,
            Body::Hello { .. } => return,
        };
        let (id, at, state) = (event.id, event.at, State::Received);
        let position = contact.append(Message {
            id,
            at,
            text,
            state,
        });
        self.unsaved.mark(Part::Message(from, position));
        // If this fails, the author sees "sent" instead of "delivered".
        let _ = self.send(from, Body::Delivered(id), moment);
    }

    /// Someone used our invite, or a contact moved to another relay.
    fn introduced(&mut self, address: Address, from: Identity, name: String, to: Destination) {
        if let Some(contact) = self.contacts.get_mut(&from) {
            contact.destination = to;
        } else {
            self.contacts
                .insert(from, Contact::new(name, self.mode, to));
        }
        let mailbox = self
            .mailboxes
            .iter_mut()
            .find(|mailbox| mailbox.address == address);
        if let Some(mailbox) = mailbox {
            self.unsaved.mark(Part::Mailbox(mailbox.owner, address));
            mailbox.owner = Some(from);
            self.unsaved.mark(Part::Mailbox(mailbox.owner, address));
        }
        self.unsaved.mark(Part::Contact(from));
    }
}
