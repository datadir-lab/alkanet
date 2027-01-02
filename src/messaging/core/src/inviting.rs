// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Invites: making them, using them, and agreeing to whoever used one. See ADR-0030.

use crate::client::{Client, CommandError};
use crate::contact::{Contact, Destination};
use crate::mailbox::{Mailbox, Offer};
use crate::names::{Doubt, Look, tidy};
use crate::records::Part;
use crate::who::Who;
use alkanet_crypto_core::{CryptoError, Identity, Moment, Sessions};
use alkanet_envelope_core::{Address, Body};
use alkanet_identity_core::Invite;
use alkanet_relays_core::Secret;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

/// How long an invite can be used, in milliseconds. Relays keep messages for the same time.
const LASTS: u64 = 14 * 24 * 3_600_000;

/// The names that are chosen when an invite is used.
#[derive(Clone, Copy, Debug)]
pub struct Names<'a> {
    /// What we call the other person. They never learn it.
    pub theirs: &'a str,
    /// What we tell them about ourselves. Empty for nothing.
    pub ours: &'a str,
}

/// An invite that nobody has used yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenInvite {
    pub address: Address,
    /// Who it is for.
    pub name: String,
    /// Milliseconds since 1970.
    pub expires_at: u64,
    /// Someone sent something else than a request, so it does not work any more.
    pub spoiled: bool,
}

impl<S: Sessions> Client<S> {
    /// Creates an invite for one person, whom we call `name`. The invite does not contain that name.
    ///
    /// # Errors
    /// If keys cannot be created.
    pub fn invite(&mut self, name: &str, moment: Moment<'_>) -> Result<Invite, CryptoError> {
        self.invite_through(None, name, moment)
    }

    /// The same, for someone whom `introduced_by` wants us to meet.
    pub(crate) fn invite_through(
        &mut self,
        introduced_by: Option<Identity>,
        name: &str,
        mut moment: Moment<'_>,
    ) -> Result<Invite, CryptoError> {
        let keys = self.sessions.publish_keys(moment.again())?;
        self.unsaved.mark(Part::Keys);
        let expires_at = moment.now + LASTS;
        let offer = Offer {
            name: tidy(name),
            keys: keys.clone(),
            expires_at,
            spoiled: false,
            introduced_by,
        };
        let address = self.open_mailbox(None, Some(offer), &mut moment);
        Ok(Invite {
            relay: self.profile.relay.clone(),
            address,
            keys,
            account: self.own.id().clone(),
            expires_at,
        })
    }

    #[must_use]
    pub fn open_invites(&self) -> Vec<OpenInvite> {
        let open = self.mailboxes.iter().filter_map(|mailbox| {
            let offer = mailbox.offer.as_ref()?;
            Some(OpenInvite {
                address: mailbox.address,
                name: offer.name.clone(),
                expires_at: offer.expires_at,
                spoiled: offer.spoiled,
            })
        });
        open.collect()
    }

    /// Makes an invite useless. Whoever tries to use it is not told.
    ///
    /// # Errors
    /// If it was used already, or does not exist.
    pub fn withdraw(&mut self, invite: Address) -> Result<(), CommandError> {
        let mut mailboxes = self.mailboxes.iter();
        let mailbox = mailboxes.find(|mailbox| mailbox.address == invite);
        let offer = mailbox.and_then(|mailbox| mailbox.offer.as_ref());
        let offer = offer.ok_or(CommandError::UnknownInvite)?;
        self.sessions.withdraw_keys(&offer.keys);
        self.mailboxes.retain(|mailbox| mailbox.address != invite);
        self.unsaved.mark(Part::Keys);
        self.unsaved.mark(Part::Mailbox(None, invite));
        Ok(())
    }

    /// Ends an invite after the first message that is no request, and never looks into its mailbox again.
    pub(crate) fn spoil(&mut self, invite: Address) {
        let mut mailboxes = self.mailboxes.iter_mut();
        let mailbox = mailboxes.find(|mailbox| mailbox.address == invite);
        if let Some(offer) = mailbox.and_then(|mailbox| mailbox.offer.as_mut()) {
            offer.spoiled = true;
            self.sessions.withdraw_keys(&offer.keys);
            self.unsaved.mark(Part::Keys);
            self.unsaved.mark(Part::Mailbox(None, invite));
        }
    }

    /// Adds the person who made `invite`, and asks them to accept us.
    ///
    /// # Errors
    /// If the invite is damaged or too old, or we already know this person.
    pub fn accept(
        &mut self,
        invite: &Invite,
        names: Names<'_>,
        mut moment: Moment<'_>,
    ) -> Result<Identity, CommandError> {
        let owner = self.sessions.owner(&invite.keys);
        let owner = owner.map_err(|_| CommandError::BadInvite)?;
        if self.contacts.contains_key(&owner) || self.is_known(&invite.account, owner) {
            return Err(CommandError::AlreadyKnown);
        }
        if invite.expires_at <= moment.now {
            return Err(CommandError::Expired);
        }
        // Only the main device signs how we met. Another device learns contacts from it.
        let own = self
            .own
            .introduce(&invite.account, &invite.keys, moment.random);
        let Some(own) = own else {
            return Err(CommandError::NotPossible);
        };
        let started = self.sessions.start(&invite.keys, moment.again());
        started.map_err(|_| CommandError::BadInvite)?;
        let (account, keys) = (invite.account.clone(), invite.keys.clone());
        let who = Who::Invited { account, keys };
        let destination = Destination {
            relay: invite.relay.clone(),
            address: invite.address,
        };
        let mut contact = Contact::new(tidy(names.theirs), self.mode, destination, who);
        contact.met = moment.now;
        contact.told = Some(tidy(names.ours));
        self.contacts.insert(owner, contact);
        self.unsaved.mark(Part::Contact(owner));
        self.unsaved.mark(Part::Session(owner));
        let hello = Body::Hello {
            name: tidy(names.ours),
            relay: self.profile.relay.clone(),
            reply_to: self.open_mailbox(Some(owner), None, &mut moment),
            account: own.encode(),
        };
        self.send_whole(owner, &hello, &mut moment)?;
        Ok(owner)
    }

    /// Makes someone who used our invite or public address a contact. Only now do they learn anything from us.
    /// [`Client::forget`] declines them instead, and they are not told.
    ///
    /// # Errors
    /// If there is no such person, or we agreed already.
    pub fn allow(&mut self, with: Identity, mut moment: Moment<'_>) -> Result<(), CommandError> {
        let contact = self.contacts.get_mut(&with);
        let contact = contact.ok_or(CommandError::UnknownContact)?;
        let keys = contact.request.take().ok_or(CommandError::AlreadyKnown)?;
        self.unsaved.mark(Part::Contact(with));
        let account = contact.who.account().cloned();
        let account = account.ok_or(CommandError::UnknownContact)?;
        self.agree(with, &account, &keys, &mut moment)
    }

    /// The contacts whose names could mislead us, and why.
    #[must_use]
    pub fn doubts(&self) -> BTreeMap<Identity, Vec<Doubt>> {
        self.doubts_among(&[])
    }

    /// The same, but also compares them with names that we use elsewhere, such as in another account.
    #[must_use]
    pub fn doubts_among(&self, elsewhere: &[String]) -> BTreeMap<Identity, Vec<Doubt>> {
        let elsewhere: Vec<_> = elsewhere
            .iter()
            .map(|name| (name, Look::of(name)))
            .collect();
        let look = |(with, contact): (&Identity, &Contact)| {
            (*with, Look::of(&contact.name), Look::of(&contact.claimed))
        };
        let looks: Vec<_> = self.contacts.iter().map(look).collect();
        let mut doubts = BTreeMap::new();
        for (with, name, claimed) in &looks {
            let others = looks.iter().filter(|(other, _, _)| other != with);
            let is_similar = |other: &Look| {
                claimed.resembles(other) || (name.resembles(other) && other.resembles(name))
            };
            let similar = others.filter(|(_, other, _)| is_similar(other));
            let similar = similar.filter_map(|(other, _, _)| self.contacts.get(other));
            let mut found: Vec<_> = similar
                .map(|other| Doubt::Resembles(other.name.clone()))
                .collect();
            let similar = elsewhere.iter().filter(|(_, other)| is_similar(other));
            found.extend(similar.map(|(name, _)| Doubt::Resembles((*name).clone())));
            if claimed.is_official() {
                found.push(Doubt::Official);
            }
            if !found.is_empty() {
                doubts.insert(*with, found);
            }
        }
        doubts
    }

    pub(crate) fn open_mailbox(
        &mut self,
        owner: Option<Identity>,
        offer: Option<Offer>,
        moment: &mut Moment<'_>,
    ) -> Address {
        let (address, secret) = (Address(moment.bytes()), Secret(moment.bytes()));
        let at = (address, self.profile.relay.clone());
        self.mailboxes.push(Mailbox::new(at, secret, owner, offer));
        self.unsaved.mark(Part::Mailbox(owner, address));
        address
    }
}
