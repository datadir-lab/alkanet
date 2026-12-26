// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Envelopes from our mailboxes.

use crate::client::Client;
use crate::contact::{Destination, Message, State};
use crate::meeting::Hello;
use crate::records::Part;
use crate::who::Standing;
use alkanet_crypto_core::{CryptoError, Identity, Moment, Sessions};
use alkanet_envelope_core::{Address, Body, Envelope, Event};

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
                    // Whoever has an invite may introduce themselves with it. It is no way into other chats.
                    Ok(event) if owner.is_none() && !matches!(event.body, Body::Hello { .. }) => {}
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

    pub(crate) fn unreadable(&mut self, owner: Option<Identity>) {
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
            account,
        } = event.body
        {
            let to = Destination {
                relay,
                address: reply_to,
            };
            let hello = Hello { name, to, account };
            self.introduced(address, from, hello, moment);
            return;
        }
        if let Body::Account(account) = &event.body {
            self.account_shown(from, account, moment);
            return;
        }
        let Some(contact) = self.contacts.get_mut(&from) else {
            return;
        };
        if contact.standing(from) == Standing::Blocked {
            self.unreadable(Some(from));
            return;
        }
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
            Body::Hello { .. } | Body::Account(_) => return,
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
}
