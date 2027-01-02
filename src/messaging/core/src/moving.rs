// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Moving to another relay (ADR-0073). Every device that writes to us gets a new mailbox at the new relay, and
//! learns about it in the chat, with the messages that older versions already understand: a hello for the
//! device of a chat, an invite without keys for every other device. An old mailbox stays until an envelope
//! arrived in a newer one of its device, and the old one is empty after that. Nothing is lost on the way.

use crate::client::{Client, CommandError};
use crate::mailbox::Mailbox;
use crate::moves::Step;
use crate::records::Part;
use alkanet_crypto_core::{Identity, Moment, Sessions};
use alkanet_envelope_core::{Address, Between, Body, Event, EventId};
use alkanet_relays_core::Secret;
use alkanet_routes_core::{Mode, address, key};
use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;

/// Whether this app can reach the relay in one of its modes, and requests to it can be encrypted.
fn is_usable(relay: &str) -> bool {
    let routes = [Mode::Fast, Mode::Private];
    key(relay).is_some() && routes.iter().any(|route| address(relay, *route).is_some())
}

impl<S: Sessions> Client<S> {
    /// Moves to another relay, where this device receives from now on. Every device that writes to us gets a
    /// new mailbox there, and learns about it in the chat once the relay has opened it. Open invites and
    /// public addresses stay at the old relay.
    ///
    /// # Errors
    /// [`CommandError::BadRelay`] if the address has no whole key or no route that this app can use, and
    /// [`CommandError::NotPossible`] if it is our relay already.
    pub fn move_relay(&mut self, relay: &str, mut moment: Moment<'_>) -> Result<(), CommandError> {
        if !is_usable(relay) {
            return Err(CommandError::BadRelay);
        }
        if relay == self.profile.relay {
            return Err(CommandError::NotPossible);
        }
        let old = core::mem::replace(&mut self.profile.relay, relay.into());
        self.unsaved.mark(Part::Profile);
        let replaced: BTreeSet<Address> = self.moving.steps.iter().map(|step| step.old).collect();
        let mut current = Vec::new();
        for mailbox in &self.mailboxes {
            if mailbox.relay == old {
                self.moving.elsewhere.insert(mailbox.address, old.clone());
            }
            let wanted = mailbox.offer.is_none() && mailbox.listing.is_none();
            if let Some(device) = mailbox.owner.filter(|_| wanted)
                && !replaced.contains(&mailbox.address)
            {
                current.push((device, mailbox.address, mailbox.next_look));
            }
        }
        let generation = self.moving.moves;
        self.moving.moves += 1;
        for (device, old, next_look) in current {
            self.replace_mailbox(device, (old, generation), next_look, &mut moment);
        }
        self.unsaved.mark(Part::Moving);
        Ok(())
    }

    /// Opens a mailbox at our relay for `device`, which replaces `old`. It is opened when the old one would be
    /// looked into next, so that the new relay does not see all of them appear at once.
    fn replace_mailbox(
        &mut self,
        device: Identity,
        (old, generation): (Address, u64),
        next_look: u64,
        moment: &mut Moment<'_>,
    ) {
        let (new, secret) = (Address(moment.bytes()), Secret(moment.bytes()));
        let at = (new, self.profile.relay.clone());
        let mut mailbox = Mailbox::new(at, secret, Some(device), None);
        mailbox.next_look = next_look;
        self.mailboxes.push(mailbox);
        self.unsaved.mark(Part::Mailbox(Some(device), new));
        self.moving.steps.push(Step {
            device,
            old,
            new,
            generation,
            announced: false,
            arrived: false,
        });
    }

    /// Someone used an invite of ours that is still at an old relay. Once we accept them, they learn about our
    /// relay now.
    pub(crate) fn invite_used_elsewhere(
        &mut self,
        address: Address,
        device: Identity,
        moment: &mut Moment<'_>,
    ) {
        let relay = self.moving.elsewhere.get(&address);
        if relay.is_none_or(|relay| *relay == self.profile.relay) {
            return;
        }
        let generation = self.moving.moves.saturating_sub(1);
        self.replace_mailbox(device, (address, generation), 0, moment);
        self.unsaved.mark(Part::Moving);
    }

    /// Sets the relay of every restored mailbox that is not at ours.
    pub(crate) fn place_mailboxes(&mut self) {
        for mailbox in &mut self.mailboxes {
            if let Some(relay) = self.moving.elsewhere.get(&mailbox.address) {
                mailbox.relay.clone_from(relay);
            }
        }
    }

    /// Tells every device about its new mailbox that the relay has opened. Until then, it would be refused.
    pub(crate) fn announce_moves(&mut self, moment: &mut Moment<'_>) {
        let waiting: Vec<Step> = self
            .moving
            .steps
            .iter()
            .filter(|step| !step.announced)
            .cloned()
            .collect();
        for step in waiting {
            let mut mailboxes = self.mailboxes.iter();
            let Some(mailbox) = mailboxes.find(|mailbox| mailbox.address == step.new) else {
                continue;
            };
            let pending = self
                .contacts
                .get(&step.device)
                .is_some_and(|it| it.request.is_some());
            if !mailbox.open || pending {
                continue;
            }
            let relay = mailbox.relay.clone();
            if self.announce(step.device, relay, step.new, moment).is_ok() {
                let steps = self.moving.steps.iter_mut();
                steps
                    .filter(|it| it.new == step.new)
                    .for_each(|it| it.announced = true);
                self.unsaved.mark(Part::Moving);
            }
        }
    }

    fn announce(
        &mut self,
        device: Identity,
        relay: String,
        address: Address,
        moment: &mut Moment<'_>,
    ) -> Result<(), CommandError> {
        if let Some(contact) = self.contacts.get(&device) {
            // Only the name that this contact already knows, never ours (ADR-0036).
            let hello = Body::Hello {
                name: contact.told.clone().unwrap_or_default(),
                relay,
                reply_to: address,
                account: Vec::new(),
            };
            // Only to that device: another device of the contact would take it for its own mailbox.
            return self.send_to_device(device, hello, moment);
        }
        let invite = Between::Invite {
            to: device.0,
            hops: 0,
            account: self.own.id().0.clone(),
            relay,
            address,
            keys: Vec::new(),
        };
        self.send_between(device, invite, moment).map(drop)
    }

    /// Sends a body to one device of a chat, and to no other.
    fn send_to_device(
        &mut self,
        device: Identity,
        body: Body,
        moment: &mut Moment<'_>,
    ) -> Result<(), CommandError> {
        let id = EventId(moment.bytes());
        let event = Event {
            id,
            at: moment.now,
            lists: self.lists_for(device),
            chain: None,
            body,
        };
        let encoded = self.numbered(Some(device), event)?;
        self.seal_for(device, &encoded, [id, id], moment)
    }

    /// An envelope arrived in a mailbox. If it is a new one, its device writes there now, and the older ones
    /// can go once they are empty.
    pub(crate) fn moving_arrived(&mut self, address: Address) {
        let mut steps = self.moving.steps.iter();
        let Some(step) = steps.find(|step| step.new == address) else {
            return;
        };
        let (device, generation) = (step.device, step.generation);
        for step in &mut self.moving.steps {
            if step.device == device && step.generation <= generation && !step.arrived {
                step.arrived = true;
                self.unsaved.mark(Part::Moving);
            }
        }
    }

    /// A mailbox was empty. If its device writes to a newer one, it is not needed any more. Returns whether it
    /// was dropped.
    pub(crate) fn moving_emptied(&mut self, address: Address) -> bool {
        let mut steps = self.moving.steps.iter();
        let Some(step) = steps.find(|step| step.old == address && step.arrived) else {
            return false;
        };
        let owner = Some(step.device);
        self.moving.steps.retain(|step| step.old != address);
        self.moving.elsewhere.remove(&address);
        self.mailboxes.retain(|mailbox| mailbox.address != address);
        self.unsaved.mark(Part::Mailbox(owner, address));
        self.unsaved.mark(Part::Moving);
        true
    }

    /// Forgets what a deleted chat had to do with a move.
    pub(crate) fn moving_forget(&mut self, chat: Identity) {
        let exists = |address: &Address| self.mailboxes.iter().any(|it| it.address == *address);
        let kept = |step: &Step| exists(&step.old) && exists(&step.new);
        let steps = core::mem::take(&mut self.moving.steps);
        self.moving.steps = steps.into_iter().filter(kept).collect();
        let elsewhere = core::mem::take(&mut self.moving.elsewhere);
        self.moving.elsewhere = elsewhere.into_iter().filter(|(it, _)| exists(it)).collect();
        self.moving.heard.remove(&chat);
        self.unsaved.mark(Part::Moving);
    }

    /// Whether news about where `device` receives, sent at `at` by its clock, is newer than the last. Remembers
    /// it if so. A relay that holds back an older move must not send us to a mailbox that is gone.
    pub(crate) fn is_newer_destination(&mut self, device: Identity, at: u64) -> bool {
        if self
            .moving
            .heard
            .get(&device)
            .is_some_and(|last| at <= *last)
        {
            return false;
        }
        self.moving.heard.insert(device, at);
        self.unsaved.mark(Part::Moving);
        true
    }
}
