// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A device that the main device removed from a list: contacts and our other devices forget its session,
//! mailboxes and waiting copies, and the removed device stops writing. See the spec about several devices,
//! section 6. An old list never brings a device back, because `Account::learn` refuses it.

use crate::client::{Client, CommandError};
use crate::devices::outgoing_part;
use crate::records::Part;
use crate::who::{NOBODY, Who};
use alkanet_crypto_core::{Identity, Moment, Sessions};
use alkanet_envelope_core::{Body, Event, EventId};
use alkanet_identity_core::{Introduction, Learned};
use alloc::vec::Vec;

impl<S: Sessions> Client<S> {
    /// Whether the main device removed this device. It keeps its chats readable, and neither sends nor receives.
    pub const fn is_removed(&self) -> bool {
        self.removed
    }

    /// How many contacts who know our account named our current list, and of how many. A hostile contact can
    /// claim to have it, so this only informs the person: until they have it, a removed device still gets
    /// what they write.
    pub fn list_reach(&self) -> (usize, usize) {
        let ours = self.own.known();
        let known = self
            .contacts
            .values()
            .filter(|contact| matches!(contact.who, Who::Known(_)) && contact.request.is_none());
        known.fold((0, 0), |(have, of), contact| {
            (have + usize::from(contact.following.yours >= ours), of + 1)
        })
    }

    /// Shows our new list to every contact who knows our account, and to every own device of `before`, the list
    /// that we had. A removed device gets it too, so that it learns why nobody reads it any more.
    pub(crate) fn show_new_list(&mut self, before: &[Identity], moment: &mut Moment<'_>) {
        self.unsaved.mark(Part::Account);
        let known = self.contacts.iter().filter(|(_, contact)| {
            matches!(contact.who, Who::Known(_)) && contact.request.is_none()
        });
        let contacts: Vec<Identity> = known.map(|(with, _)| *with).collect();
        for contact in contacts {
            // A contact who misses it is shown it again when they name the old one.
            let _ = self.show_account(contact, &NOBODY, &[], moment);
        }
        let me = self.own.id().clone();
        let Some(introduction) = self.own.introduce(&me, &[], moment.random) else {
            return;
        };
        let event = Event {
            id: EventId(moment.bytes()),
            at: moment.now,
            lists: Some(self.own_lists()),
            chain: None,
            body: Body::Account(introduction.encode()),
        };
        // Numbered once in our own chain, and the same for every own device, like a copy of a message.
        let Ok(event) = self.numbered(None, event) else {
            return;
        };
        for device in before {
            let id = EventId(moment.bytes());
            // A device that has no session with us yet starts with the newest list when it has one.
            let _ = self.seal_for(*device, &event, [id, id], moment);
        }
    }

    /// Another own device showed our list. Only a valid, newer one signed by our main device counts.
    pub(crate) fn own_list_shown(&mut self, shown: &[u8], now: u64) {
        let Ok(shown) = Introduction::decode(shown) else {
            return;
        };
        let before = self.own_listed();
        let me = self.me();
        match self.own.learn(shown.proof, me, now, &self.sessions) {
            Ok(Learned::Kept) => {
                self.unsaved.mark(Part::Account);
                let after = self.own_listed();
                let gone = before.into_iter().filter(|device| !after.contains(device));
                gone.for_each(|device| self.forget_device(me, device));
            }
            Ok(Learned::Removed) => self.was_removed(),
            Err(_) => {}
        }
    }

    /// This device is not listed any more. What it has stays readable, but it closes its mailboxes.
    fn was_removed(&mut self) {
        self.removed = true;
        self.unsaved.mark(Part::Account);
        for mailbox in core::mem::take(&mut self.mailboxes) {
            self.unsaved.mark(mailbox.part());
        }
    }

    /// Forgets one device of the contact of `chat`, or of our own account if `chat` is our identity: where it
    /// receives, what waits for it, its session and the mailboxes in which it writes to us. If it is the device
    /// that names the chat, the chat and its messages stay.
    pub(crate) fn forget_device(&mut self, chat: Identity, device: Identity) {
        self.forget_lane(chat, device);
        self.forget_keys(device);
    }

    /// Forgets the session and mailboxes of a device, and keeps what waits for it.
    pub(crate) fn forget_keys(&mut self, device: Identity) {
        self.sessions.forget(device);
        self.unsaved.mark(Part::Session(device));
        self.offered.remove(&device);
        let mailboxes = core::mem::take(&mut self.mailboxes);
        let (gone, kept): (Vec<_>, Vec<_>) = mailboxes
            .into_iter()
            .partition(|mailbox| mailbox.owner == Some(device));
        self.mailboxes = kept;
        for mailbox in gone {
            self.unsaved.mark(mailbox.part());
        }
    }

    fn forget_lane(&mut self, chat: Identity, device: Identity) {
        let waiting = if chat == self.me() {
            let peer = self.own_devices.remove(&device);
            peer.map(|peer| peer.outbox)
        } else if let Some(contact) = self.contacts.get_mut(&chat) {
            if device == chat {
                contact.destination.relay.clear();
                self.unsaved.mark(Part::Contact(chat));
                Some(core::mem::take(&mut contact.outbox))
            } else {
                contact.peers.remove(&device).map(|peer| peer.outbox)
            }
        } else {
            None
        };
        let Some(waiting) = waiting else {
            return;
        };
        if device != chat {
            self.unsaved.mark(Part::Peer(chat, device));
        }
        for (sealed, _) in waiting.iter() {
            self.unsaved
                .mark(outgoing_part((chat, device), sealed.number));
        }
    }

    /// Removes an own device that is not listed any more once the last copy for it, our new list, has left.
    pub(crate) fn drop_gone_devices(&mut self) {
        let listed = self.own_listed();
        let gone = self.own_devices.iter().filter(|(device, peer)| {
            !listed.contains(device) && peer.outbox.iter().next().is_none()
        });
        let gone: Vec<Identity> = gone.map(|(device, _)| *device).collect();
        let me = self.me();
        for device in gone {
            self.forget_device(me, device);
        }
    }

    /// Whether a device of the contact of `chat` may write to us. Once we know their account, the device that
    /// names the chat counts only while it is listed, like the others.
    pub(crate) fn is_listed_in_chat(&self, chat: Identity, owner: Identity, now: u64) -> bool {
        match self.contacts.get(&chat).map(|contact| &contact.who) {
            Some(Who::Known(account)) if owner == chat => {
                let mut devices = account.proof().list.devices.iter();
                devices.any(|device| device.identity == owner)
            }
            Some(Who::Known(account)) => account.devices(now).contains(&owner),
            _ => owner == chat,
        }
    }

    /// A removed device cannot send.
    pub(crate) const fn check_listed(&self) -> Result<(), CommandError> {
        if self.removed {
            Err(CommandError::Removed)
        } else {
            Ok(())
        }
    }
}
