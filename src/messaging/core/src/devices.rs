// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The other devices of a contact. Each has its own session, mailbox and outbox, and none is shared, so that
//! removing one changes no other (spec about several devices, section 5). The chat keeps the identity of the
//! device we met first as its name, and that device keeps the fields of [`Contact`].

use crate::client::Client;
use crate::contact::{Contact, Destination, Outgoing};
use crate::records::{self, Part};
use crate::restoring::Damaged;
use alkanet_crypto_core::{Identity, Sessions};
use alkanet_envelope_core::{Address, EventId, FormatError, Reader, Writer};
use alkanet_routes_core::{Mode, Queue};
use alloc::vec::Vec;
use core::iter;

/// Another device of a contact.
#[derive(Debug, Default)]
pub struct Peer {
    /// `None` until we know the mailbox in which it receives from us.
    pub(crate) destination: Option<Destination>,
    pub(crate) outbox: Queue<Outgoing>,
    pub(crate) next_try: u64,
}

impl Peer {
    pub(crate) fn write(&self) -> Writer {
        let writer = records::write();
        match &self.destination {
            Some(destination) => writer
                .byte(1)
                .fixed(&destination.address.0)
                .sized(destination.relay.as_bytes()),
            None => writer.byte(0),
        }
    }

    pub(crate) fn read(value: &mut Reader<'_>) -> Result<Self, FormatError> {
        let destination = match value.byte()? {
            0 => None,
            1 => Some(Destination {
                address: Address(value.fixed()?),
                relay: value.text()?,
            }),
            _ => return Err(FormatError::Invalid),
        };
        Ok(Self {
            destination,
            ..Self::default()
        })
    }
}

/// One device of a contact, and what waits for it.
pub struct Lane<'a> {
    pub device: Identity,
    pub destination: Option<&'a Destination>,
    pub outbox: &'a Queue<Outgoing>,
    pub next_try: u64,
}

impl Contact {
    /// Every device that we write to, starting with the one that names the chat.
    pub(crate) fn lanes(&self, chat: Identity) -> impl Iterator<Item = Lane<'_>> {
        let first = Lane {
            device: chat,
            destination: Some(&self.destination),
            outbox: &self.outbox,
            next_try: self.next_try,
        };
        let others = self.peers.iter().map(|(device, peer)| Lane {
            device: *device,
            destination: peer.destination.as_ref(),
            outbox: &peer.outbox,
            next_try: peer.next_try,
        });
        iter::once(first).chain(others)
    }

    /// The outboxes of all devices, to change them all.
    pub(crate) fn outboxes(
        &mut self,
        chat: Identity,
    ) -> impl Iterator<Item = (Identity, &mut Queue<Outgoing>)> {
        let others = self.peers.iter_mut();
        let others = others.map(|(device, peer)| (*device, &mut peer.outbox));
        iter::once((chat, &mut self.outbox)).chain(others)
    }

    /// The outbox of one device and when to try it again, or `None` if it is not a device of this chat.
    pub(crate) fn lane_mut(
        &mut self,
        chat: Identity,
        device: Identity,
    ) -> Option<(&mut Queue<Outgoing>, &mut u64)> {
        if device == chat {
            return Some((&mut self.outbox, &mut self.next_try));
        }
        let peer = self.peers.get_mut(&device)?;
        Some((&mut peer.outbox, &mut peer.next_try))
    }

    /// Queues a sealed event for one device, and returns its number.
    pub(crate) fn queue_for(
        &mut self,
        (chat, device): (Identity, Identity),
        [id, of]: [EventId; 2],
        envelope: Vec<u8>,
    ) -> Option<u64> {
        let mode: Mode = self.mode;
        let (outbox, _) = self.lane_mut(chat, device)?;
        let last = outbox.iter().last();
        let number = last.map_or(0, |(sealed, _)| sealed.number + 1);
        let sealed = Outgoing {
            number,
            id,
            of,
            envelope,
        };
        outbox.push(sealed, mode);
        Some(number)
    }
}

/// Where a sealed event for this device of the chat is saved.
pub fn outgoing_part((chat, device): (Identity, Identity), number: u64) -> Part {
    if chat == device {
        Part::Outgoing(chat, number)
    } else {
        Part::PeerOutgoing(chat, device, number)
    }
}

impl Contact {
    /// What is saved for another device of this contact, or `None` if it is gone.
    pub(crate) fn peer_value(&self, part: Part) -> Option<Writer> {
        match part {
            Part::Peer(_, device) => self.peers.get(&device).map(Peer::write),
            Part::PeerOutgoing(_, device, number) => {
                let mut waiting = self.peers.get(&device)?.outbox.iter();
                let wanted = waiting.find(|(sealed, _)| sealed.number == number);
                wanted.map(|(sealed, mode)| sealed.write(*mode))
            }
            _ => None,
        }
    }
}

impl<S: Sessions> Client<S> {
    /// Reads what [`Contact::peer_value`] wrote. The contact comes first, because its part sorts before.
    pub(crate) fn add_peer(&mut self, part: Part, value: &mut Reader<'_>) -> Result<(), Damaged> {
        match part {
            Part::Peer(chat, device) => {
                let peer = Peer::read(value)?;
                self.known(chat)?.peers.insert(device, peer);
            }
            Part::PeerOutgoing(chat, device, number) => {
                let (sealed, mode) = Outgoing::read(number, value)?;
                let peer = self.known(chat)?.peers.get_mut(&device).ok_or(Damaged)?;
                peer.outbox.push(sealed, mode);
            }
            _ => {}
        }
        Ok(())
    }

    /// The chat to which a device belongs: a contact we met with it, or another device of one.
    pub(crate) fn chat_of(&self, device: Identity) -> Option<Identity> {
        if self.contacts.contains_key(&device) {
            return Some(device);
        }
        let mut contacts = self.contacts.iter();
        let found = contacts.find(|(_, contact)| contact.peers.contains_key(&device));
        found.map(|(chat, _)| *chat)
    }
}
