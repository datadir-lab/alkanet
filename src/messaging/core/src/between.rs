// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! How the devices of two accounts, or of one, get sessions with each other without a server, and what our own
//! devices tell each other. An invite is checked against the signed list of the account that it claims, never
//! trusted because of who passed it on. Only the lower identity starts a session, so that there is one per pair.

use crate::client::{Client, CommandError};
use crate::contact::Destination;
use crate::records::Part;
use crate::who::Who;
use alkanet_crypto_core::{Identity, Moment, PublicKey, Sessions};
use alkanet_envelope_core::{Between, Body, Event, EventId, MAX_HOPS};
use alloc::boxed::Box;
use alloc::vec::Vec;

impl<S: Sessions> Client<S> {
    /// The devices of our own account that this device writes to.
    pub(crate) fn own_listed(&self) -> Vec<Identity> {
        let me = self.me();
        let devices = self.own.proof().list.devices.iter();
        devices
            .map(|device| device.identity)
            .filter(|device| *device != me)
            .collect()
    }

    /// Whether `device` is listed in the account `account`: ours, or that of a contact.
    fn is_listed(&self, account: &PublicKey, device: Identity, now: u64) -> bool {
        if account == self.own.id() {
            return self.own_listed().contains(&device);
        }
        self.contacts.values().any(|contact| match &contact.who {
            Who::Known(known) => known.id() == account && known.devices(now).contains(&device),
            _ => false,
        })
    }

    /// Where a device receives from us, if we know it.
    pub(crate) fn destination_of(&self, device: Identity) -> Option<Destination> {
        if let Some(peer) = self.own_devices.get(&device) {
            return peer.destination.clone();
        }
        let chat = self.chat_of(device)?;
        let contact = self.contacts.get(&chat)?;
        let mut lanes = contact.lanes(chat);
        let lane = lanes.find(|lane| lane.device == device)?;
        lane.destination.cloned()
    }

    fn set_destination(&mut self, device: Identity, destination: Destination) {
        let me = self.me();
        if self.own_listed().contains(&device) {
            let peer = self.own_devices.entry(device).or_default();
            peer.destination = Some(destination);
            self.unsaved.mark(Part::Peer(me, device));
            return;
        }
        let Some(chat) = self.chat_of(device) else {
            return;
        };
        let Some(contact) = self.contacts.get_mut(&chat) else {
            return;
        };
        if device == chat {
            contact.destination = destination;
            self.unsaved.mark(Part::Contact(chat));
        } else {
            let peer = contact.peers.entry(device).or_default();
            peer.destination = Some(destination);
            self.unsaved.mark(Part::Peer(chat, device));
        }
    }

    /// The device to which an invite for `to` goes next: `to` itself, the device of the chat it belongs to, or
    /// our main device. `None` if `to` is not listed anywhere.
    fn next_hop(&self, to: Identity) -> Option<Identity> {
        if self.destination_of(to).is_some() {
            return Some(to);
        }
        let own = self.own_listed().contains(&to);
        let chat = self.chat_of(to);
        if !own && let Some(chat) = chat.filter(|chat| self.destination_of(*chat).is_some()) {
            return Some(chat);
        }
        let main = self.own.proof().terms.last().map(|term| &term.main);
        let devices = self.own.proof().list.devices.iter();
        let mut mains = devices.filter(|device| Some(&device.key) == main);
        let main = mains.next().map(|device| device.identity)?;
        let reachable =
            |main: &Identity| *main != self.me() && self.destination_of(*main).is_some();
        (own || chat.is_some()).then_some(main).filter(reachable)
    }

    /// Sends an event that only devices read, to one device.
    pub(crate) fn send_between(
        &mut self,
        device: Identity,
        between: Between,
        moment: &mut Moment<'_>,
    ) -> Result<EventId, CommandError> {
        self.send_to_device(device, None, Body::Between(Box::new(between)), moment)
    }

    /// Sends an event to one device, which belongs to the whole `of` or stands for itself.
    pub(crate) fn send_to_device(
        &mut self,
        device: Identity,
        of: Option<EventId>,
        body: Body,
        moment: &mut Moment<'_>,
    ) -> Result<EventId, CommandError> {
        let id = EventId(moment.bytes());
        let (account, lists) = if self.own_listed().contains(&device) {
            (None, Some(self.own_lists()))
        } else {
            let chat = self.chat_of(device);
            (chat, chat.and_then(|chat| self.lists_for(chat)))
        };
        let event = Event {
            id,
            at: moment.now,
            lists,
            chain: None,
            body,
        };
        let encoded = self.numbered(account, event)?;
        self.seal_for(device, &encoded, [id, of.unwrap_or(id)], moment)?;
        Ok(id)
    }

    /// Offers a session to every listed device that has none with us, if ours is the higher identity. Runs with
    /// every round of work, and tells our own devices about contacts that they may not know.
    pub(crate) fn meet_devices(&mut self, moment: &mut Moment<'_>) {
        if self.own_listed().is_empty() {
            return;
        }
        let me = self.me();
        let mut wanted = self.own_listed();
        for (chat, contact) in &self.contacts {
            if let Who::Known(account) = &contact.who
                && contact.request.is_none()
            {
                wanted.extend(account.devices(moment.now).into_iter().chain([*chat]));
            }
        }
        for device in wanted {
            let known = self
                .destination_of(device)
                .is_some_and(|it| !it.relay.is_empty());
            let waiting = self.offered.contains(&device) || self.next_hop(device).is_none();
            if device > me || known || waiting {
                continue;
            }
            if self.offer_device(device, moment).is_ok() {
                self.offered.insert(device);
            }
        }
        self.tell_contacts(moment);
    }

    /// Opens a mailbox for `to`, and sends it keys with which it can start a session with us.
    pub(crate) fn offer_device(
        &mut self,
        to: Identity,
        moment: &mut Moment<'_>,
    ) -> Result<Between, CommandError> {
        let keys = self.sessions.publish_keys(moment.again())?;
        self.unsaved.mark(Part::Keys);
        let address = self.open_mailbox(Some(to), None, moment);
        let invite = Between::Invite {
            to: to.0,
            hops: 0,
            account: self.own.id().0.clone(),
            relay: self.profile.relay.clone(),
            address,
            keys,
        };
        if let Some(next) = self.next_hop(to) {
            // In the test bed, it is handed over directly instead.
            let _ = self.send_between(next, invite.clone(), moment);
        }
        Ok(invite)
    }

    /// Handles an invite from `from`: for us, or to pass on.
    pub(crate) fn device_invite(
        &mut self,
        from: Identity,
        invite: Between,
        moment: &mut Moment<'_>,
    ) {
        let Between::Invite {
            to,
            hops,
            account,
            relay,
            address,
            keys,
        } = invite
        else {
            return;
        };
        let (to, account, me) = (Identity(to), PublicKey(account), self.me());
        if to != me {
            let next = self.next_hop(to).filter(|next| *next != from);
            if let Some(next) = next.filter(|_| hops < MAX_HOPS) {
                let invite = Between::Invite {
                    to: to.0,
                    hops: hops + 1,
                    account: account.0,
                    relay,
                    address,
                    keys,
                };
                let _ = self.send_between(next, invite, moment);
            }
            return;
        }
        let destination = Destination { relay, address };
        if keys.is_empty() {
            // The answer on the session that we offered: it comes from the device whose mailbox it used.
            if self.is_listed(&account, from, moment.now) {
                self.set_destination(from, destination);
            }
            return;
        }
        let _ = self.accept_device(&account, &keys, destination, moment);
    }

    /// Starts a session with keys that a listed device of `account` sent, and answers on it.
    pub(crate) fn accept_device(
        &mut self,
        account: &PublicKey,
        keys: &[u8],
        destination: Destination,
        moment: &mut Moment<'_>,
    ) -> Result<(), CommandError> {
        let owner = self.sessions.owner(keys)?;
        let known = self
            .destination_of(owner)
            .is_some_and(|it| !it.relay.is_empty());
        if owner <= self.me() || known || !self.is_listed(account, owner, moment.now) {
            return Err(CommandError::NotPossible);
        }
        let started = self.sessions.start(keys, moment.again())?;
        self.unsaved.mark(Part::Session(started));
        self.set_destination(owner, destination);
        let address = self.open_mailbox(Some(owner), None, moment);
        let answer = Between::Invite {
            to: owner.0,
            hops: 0,
            account: self.own.id().0.clone(),
            relay: self.profile.relay.clone(),
            address,
            keys: Vec::new(),
        };
        self.send_between(owner, answer, moment).map(drop)
    }
}
