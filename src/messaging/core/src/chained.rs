// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Numbers the events that we write, and checks the numbers of the events that we read (ADR-0072). A fork in a
//! contact's chat blocks it until the person asked them in another way. A fork of one of our own devices is shown
//! in the device list and in the chats that its copies wrote to.

use crate::chains::Chains;
use crate::client::Client;
use crate::lists::Change;
use crate::records::Part;
use alkanet_crypto_core::{Identity, Sessions};
use alkanet_envelope_core::{Event, FormatError, LABEL, Lists, unpadded};
use alloc::vec::Vec;

/// Written before the bytes of an envelope when they are hashed, so that the hash means nothing else.
const ENVELOPE: &[u8] = b"alkanet opened envelope 1";

impl<S: Sessions> Client<S> {
    /// What an event to our own devices names: they know our list.
    pub(crate) fn own_lists(&self) -> Lists {
        let known = self.own.known();
        Lists {
            yours: known,
            mine: known,
        }
    }

    /// The chains with an account: a contact's by its chat, or ours for `None`.
    fn chains_mut(&mut self, account: Option<Identity>) -> Option<&mut Chains> {
        match account {
            None => Some(&mut self.own_chains),
            Some(chat) => self
                .contacts
                .get_mut(&chat)
                .map(|contact| &mut contact.chains),
        }
    }

    /// Encodes an event for an account. With lists it takes the next number of our chain to that account, which
    /// is saved together with the sealed event, so that a crash never reuses it.
    pub(crate) fn numbered(
        &mut self,
        account: Option<Identity>,
        mut event: Event,
    ) -> Result<Vec<u8>, FormatError> {
        if event.lists.is_none() {
            return event.encode();
        }
        let Some(chains) = self.chains_mut(account) else {
            return event.encode();
        };
        let before = chains.ours;
        event.chain = Some(chains.ours.next());
        let encoded = event.encode();
        let hash = encoded
            .as_ref()
            .ok()
            .and_then(|encoded| unpadded(encoded).ok())
            .map(|bytes| self.sessions.hash(LABEL, bytes));
        let Some(chains) = self.chains_mut(account) else {
            return encoded;
        };
        match hash {
            Some(hash) => chains.ours.last = Some(hash),
            None => chains.ours = before,
        }
        self.unsaved.mark(Part::Chains(account));
        encoded
    }

    /// Checks an opened event against what its author device sent before, and returns whether it fits. `account`
    /// is the chat of a contact, or `None` for our own devices.
    pub(crate) fn chained(
        &mut self,
        (device, account): (Identity, Option<Identity>),
        padded: &[u8],
        event: &Event,
        now: u64,
    ) -> bool {
        let Ok(bytes) = unpadded(padded) else {
            return true;
        };
        let hash = self.sessions.hash(LABEL, bytes);
        let Some(chains) = self.chains_mut(account) else {
            return true;
        };
        let fits = chains
            .heard
            .entry(device)
            .or_default()
            .fits(event.chain, hash);
        self.unsaved.mark(Part::Chains(account));
        if !fits {
            self.forked(device, account, now);
        }
        fits
    }

    /// Keeps the short hash of an envelope that was opened.
    pub(crate) fn envelope_opened(
        &mut self,
        (device, account): (Identity, Option<Identity>),
        sealed: &[u8],
    ) {
        let short = self.short_hash(sealed);
        if let Some(chains) = self.chains_mut(account) {
            chains.opened(device, short);
            self.unsaved.mark(Part::Chains(account));
        }
    }

    /// A message key was used before. If the bytes differ from every envelope opened, a copy of the device
    /// continued the same session. The same bytes again come from a relay, and say nothing.
    pub(crate) fn repeated(
        &mut self,
        (device, account): (Identity, Option<Identity>),
        sealed: &[u8],
        now: u64,
    ) {
        let short = self.short_hash(sealed);
        let Some(chains) = self.chains_mut(account) else {
            return;
        };
        // Without any envelope kept, for example in records from before this version, a repeat says nothing.
        let known = chains
            .opened
            .get(&device)
            .is_some_and(|opened| !opened.is_empty());
        if known && !chains.was_opened(device, &short) {
            self.forked(device, account, now);
        }
    }

    /// A copy of one of our devices wrote this to the chat `chat`, so the chat shows it.
    pub(crate) fn own_copy_from(&mut self, device: Identity, chat: Identity) {
        if !self.own_chains.forked.contains(&device) {
            return;
        }
        if let Some(contact) = self.contacts.get_mut(&chat)
            && contact.chains.own_forked.insert(device)
        {
            self.unsaved.mark(Part::Chains(Some(chat)));
        }
    }

    /// Forgets what a device sent before its new session.
    pub(crate) fn restart_chain(&mut self, device: Identity) {
        let account = if self.own_listed().contains(&device) {
            None
        } else {
            Some(self.chat_of(device).unwrap_or(device))
        };
        if let Some(chains) = self.chains_mut(account) {
            chains.heard.remove(&device);
            chains.opened.remove(&device);
            self.unsaved.mark(Part::Chains(account));
        }
    }

    /// Our own devices that seem to run twice, for example because someone copied one. Nothing is blocked.
    #[must_use]
    pub fn copied_devices(&self) -> Vec<Identity> {
        self.own_chains.forked.iter().copied().collect()
    }

    fn forked(&mut self, device: Identity, account: Option<Identity>, now: u64) {
        self.unsaved.mark(Part::Chains(account));
        let Some(chat) = account else {
            self.own_chains.forked.insert(device);
            return;
        };
        let Some(contact) = self.contacts.get_mut(&chat) else {
            return;
        };
        contact.chains.forked.insert(device);
        if !contact.chains.blocked {
            contact.chains.blocked = true;
            contact.add_line(now, Change::Copied);
            self.unsaved.mark(Part::Contact(chat));
        }
    }

    fn short_hash(&self, sealed: &[u8]) -> [u8; 16] {
        let hash = self.sessions.hash(ENVELOPE, sealed);
        let mut short = [0; 16];
        short.copy_from_slice(&hash[..16]);
        short
    }
}
