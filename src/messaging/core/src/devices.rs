// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The other devices of a contact. Each has its own session, mailbox and outbox, and none is shared, so that
//! removing one changes no other (spec about several devices, section 5). The chat keeps the identity of the
//! device we met first as its name, and that device keeps the fields of [`Contact`].

use crate::client::{Client, CommandError, EXPIRES_AFTER};
use crate::contact::{Contact, Destination, Outgoing};
use crate::records::{self, Part};
use crate::restoring::Damaged;
use crate::who::Who;
use alkanet_crypto_core::{Identity, Moment, Sessions};
use alkanet_envelope_core::{Address, Envelope, EventId, FormatError, Reader, Writer};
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
    fn value(&self, part: Part) -> Option<Writer> {
        match part {
            Part::Peer(..) => Some(self.write()),
            Part::PeerOutgoing(_, _, number) => {
                let mut waiting = self.outbox.iter();
                let wanted = waiting.find(|(sealed, _)| sealed.number == number);
                wanted.map(|(sealed, mode)| sealed.write(*mode))
            }
            _ => None,
        }
    }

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
            destination: Some(&self.destination).filter(|it| !it.relay.is_empty()),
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
        (envelope, after): (Vec<u8>, u64),
    ) -> Option<u64> {
        let mode: Mode = self.mode;
        let (outbox, _) = self.lane_mut(chat, device)?;
        Some(push(outbox, mode, [id, of], (envelope, after)))
    }
}

/// Queues a sealed event, and returns its number.
fn push(
    outbox: &mut Queue<Outgoing>,
    mode: Mode,
    [id, of]: [EventId; 2],
    (envelope, after): (Vec<u8>, u64),
) -> u64 {
    let last = outbox.iter().last();
    let number = last.map_or(0, |(sealed, _)| sealed.number + 1);
    let sealed = Outgoing {
        number,
        id,
        of,
        envelope,
        after,
    };
    outbox.push(sealed, mode);
    number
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
        let (Part::Peer(_, device) | Part::PeerOutgoing(_, device, _)) = part else {
            return None;
        };
        self.peers.get(&device)?.value(part)
    }
}

impl<S: Sessions> Client<S> {
    /// Reads what [`Contact::peer_value`] wrote. The contact comes first, because its part sorts before.
    pub(crate) fn add_peer(&mut self, part: Part, value: &mut Reader<'_>) -> Result<(), Damaged> {
        match part {
            Part::Peer(chat, device) if chat == self.me() => {
                self.own_devices.insert(device, Peer::read(value)?);
            }
            Part::Peer(chat, device) => {
                let peer = Peer::read(value)?;
                self.known(chat)?.peers.insert(device, peer);
            }
            Part::PeerOutgoing(chat, device, number) => {
                let (sealed, mode) = Outgoing::read(number, value)?;
                let peer = if chat == self.me() {
                    self.own_devices.get_mut(&device)
                } else {
                    self.known(chat)?.peers.get_mut(&device)
                };
                peer.ok_or(Damaged)?.outbox.push(sealed, mode);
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
        if let Some((chat, _)) = found {
            return Some(*chat);
        }
        // A listed device that has no session with us yet.
        let mut contacts = self.contacts.iter();
        let listed = contacts.find(|(_, contact)| match &contact.who {
            Who::Known(account) => account.key_of(device).is_some(),
            _ => false,
        });
        listed.map(|(chat, _)| *chat)
    }

    /// Seals an event for one device of a contact, or of our own, and queues it.
    pub(crate) fn seal_for(
        &mut self,
        device: Identity,
        event: &[u8],
        ids: [EventId; 2],
        moment: &mut Moment<'_>,
    ) -> Result<(), CommandError> {
        self.seal_held(device, event, (ids, 0), moment)
    }

    /// The same, but it is not sent before `after`, by our clock.
    pub(crate) fn seal_held(
        &mut self,
        device: Identity,
        event: &[u8],
        (ids, after): ([EventId; 2], u64),
        moment: &mut Moment<'_>,
    ) -> Result<(), CommandError> {
        let destination = self.destination_of(device);
        let destination = destination.ok_or(CommandError::UnknownContact)?;
        self.unsaved.mark(Part::Session(device));
        let envelope = Envelope {
            to: destination.address,
            expires_at: moment.now + EXPIRES_AFTER,
            sealed: self.sessions.seal(device, event, moment.again())?,
        };
        let envelope = envelope.encode()?;
        let me = self.me();
        let part = if let Some(peer) = self.own_devices.get_mut(&device) {
            let number = push(&mut peer.outbox, self.mode, ids, (envelope, after));
            Part::PeerOutgoing(me, device, number)
        } else {
            let chat = self.chat_of(device).ok_or(CommandError::UnknownContact)?;
            let contact = self.contacts.get_mut(&chat);
            let contact = contact.ok_or(CommandError::UnknownContact)?;
            let number = contact.queue_for((chat, device), ids, (envelope, after));
            outgoing_part((chat, device), number.ok_or(CommandError::UnknownContact)?)
        };
        self.unsaved.mark(part);
        Ok(())
    }

    /// What is saved for another device of a contact or of our own account, or `None` if it is gone.
    pub(crate) fn peer_value(&self, part: Part) -> Option<Writer> {
        let chat = part.chat()?;
        if chat == self.me() {
            let (Part::Peer(_, device) | Part::PeerOutgoing(_, device, _)) = part else {
                return None;
            };
            return self.own_devices.get(&device)?.value(part);
        }
        self.contacts.get(&chat)?.peer_value(part)
    }
}
