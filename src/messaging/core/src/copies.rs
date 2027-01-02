// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What our own devices tell each other: contacts that one of them met, and copies of what we wrote, so that
//! every device shows our sent messages in the right chat, once. The state of chats is in `syncing.rs`.

use crate::client::Client;
use crate::contact::{Contact, Destination, Message, State};
use crate::noted::Notes;
use crate::records::Part;
use crate::who::Who;
use alkanet_crypto_core::{Identity, Moment, Sessions};
use alkanet_envelope_core::{Address, Between, Body, Chain, Event, EventId};
use alkanet_identity_core::Account;
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

/// Where the chat's own device is not known yet, on a device that learned the contact from another own device.
pub const UNKNOWN: Destination = Destination {
    relay: String::new(),
    address: Address([0; 32]),
};

impl<S: Sessions> Client<S> {
    /// Tells each own device once per start about every contact whose account we know.
    pub(crate) fn tell_contacts(&mut self, moment: &mut Moment<'_>) {
        let own = self.own_listed();
        let mut telling = Vec::new();
        for (chat, contact) in &self.contacts {
            let Who::Known(account) = &contact.who else {
                continue;
            };
            if contact.request.is_some() {
                continue;
            }
            for device in own.iter().filter(|it| self.destination_of(**it).is_some()) {
                if !self.told.contains(&(*chat, *device)) {
                    let name = contact.name.clone();
                    let added = Between::ContactAdded {
                        chat: chat.0,
                        name,
                        account: account.save(),
                        met: contact.met,
                    };
                    telling.push((*chat, *device, added));
                }
            }
        }
        for (chat, device, added) in telling {
            if self.send_between_whole(device, added, moment).is_ok() {
                self.told.insert((chat, device));
            }
        }
    }
    /// Handles an event from one of our own listed devices. A contact too large for one event arrives in parts.
    pub(crate) fn from_own_device(
        &mut self,
        from: Identity,
        event: Event,
        moment: &mut Moment<'_>,
    ) {
        let Some(Body::Between(between)) = self.joined(from, event.body, moment.now) else {
            return;
        };
        if let Between::OwnCopy { chat, .. } = &*between {
            self.own_copy_from(from, Identity(*chat));
        }
        self.own_event(from, (event.id, event.at), *between, moment);
    }

    /// Handles what one of our own listed devices sent.
    fn own_event(
        &mut self,
        from: Identity,
        (id, at): (EventId, u64),
        between: Between,
        moment: &mut Moment<'_>,
    ) {
        match between {
            Between::Invite { .. } => self.device_invite(from, between, moment),
            Between::OwnCopy { chat, body } => self.copied(Identity(chat), (id, at), *body),
            Between::ContactAdded {
                chat,
                name,
                account,
                met,
            } => self.contact_added(Identity(chat), name, &account, met),
            Between::Read { chat, ids } => self.read_elsewhere(Identity(chat), &ids, moment.now),
            Between::Settings {
                chat,
                setting,
                version,
            } => {
                if !self.deleted_since(Identity(chat), at) {
                    self.settings_from(from, Identity(chat), setting, &version);
                }
            }
            Between::Forgotten { chat, at } => self.forgotten_from(Identity(chat), at),
        }
    }

    /// A contact that another own device met, unless we deleted the chat after that meeting.
    fn contact_added(&mut self, chat: Identity, name: String, account: &[u8], met: u64) {
        let Ok(account) = Account::restore(account) else {
            return self.unreadable(None);
        };
        let known = self.contacts.contains_key(&chat) || chat == self.me();
        if known || self.deleted_since(chat, met) {
            return;
        }
        let mut contact = Contact::new(name, self.mode, UNKNOWN, Who::Known(account));
        contact.met = met;
        self.contacts.insert(chat, contact);
        self.unsaved.mark(Part::Contact(chat));
    }
    /// What we wrote on another device, shown here once, as sent by us.
    fn copied(&mut self, chat: Identity, (id, at): (EventId, u64), body: Body) {
        let Some(contact) = self.contacts.get_mut(&chat) else {
            return;
        };
        if !contact.seen.insert(id) {
            return;
        }
        let Body::Text(text) = body else {
            return;
        };
        let message = Message {
            id,
            at,
            text,
            attachment: None,
            notes: Notes::default(),
            state: State::Sent,
        };
        let _ = self.append(chat, message);
    }
    /// The copy of an event for our own devices, if it is of a kind that they show.
    pub(crate) fn own_copy(&self, chat: Identity, body: &Body) -> Option<Body> {
        if self.own_listed().is_empty() {
            return None;
        }
        let copy = Between::OwnCopy {
            chat: chat.0,
            body: Box::new(body.clone()),
        };
        let event = Event {
            id: EventId([0; 16]),
            at: 0,
            // As large as the copy that is sent.
            lists: Some(self.own_lists()),
            chain: Some(Chain {
                number: u64::MAX,
                previous: [0; 32],
            }),
            body: Body::Between(Box::new(copy)),
        };
        event.encode().ok().map(|_| event.body)
    }
}
