// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Our public address: anyone who knows it can ask us. See ADR-0038.

use crate::client::{Client, CommandError};
use crate::contact::Contact;
use crate::listing::{Listing, Published};
use crate::mailbox::Mailbox;
use crate::meeting::Hello;
use crate::names::tidy;
use crate::records::Part;
use crate::who::Who;
use alkanet_crypto_core::{Identity, Moment, PublicKey, Sessions};
use alkanet_envelope_core::{Address, Body};
use alkanet_identity_core::{PublicAddress, Shown};
use alkanet_relays_core::MAX_MESSAGE;
use alloc::string::String;
use alloc::vec::Vec;

/// How many people can wait for an answer. The requests of others wait at the relay.
const MAX_REQUESTS: usize = 20;

/// The longest card that fits one message to a relay. The request around it and its sealing need less than 200
/// bytes. Larger cards would need parts, which relays do not know yet.
const MAX_CARD: usize = MAX_MESSAGE - 200;

/// Our public address, and how it is doing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenAddress {
    pub public: PublicAddress,
    /// Whether people can find us there now.
    pub shown: bool,
    /// Whether the relay is too old for public addresses.
    pub refused: bool,
    /// Whether our account changed so often that its card no longer fits on a relay.
    pub too_large: bool,
}

impl<S: Sessions> Client<S> {
    /// Opens a public address. An older one is given up, and people whom we accepted there stay contacts.
    ///
    /// # Errors
    /// If this account has private chats, its card would not fit on a relay, or keys cannot be created.
    pub fn open_address(&mut self, mut moment: Moment<'_>) -> Result<PublicAddress, CommandError> {
        let is_new = self.contacts.is_empty() && self.mailboxes.is_empty();
        if !(self.is_public || is_new && self.searches.is_empty()) {
            return Err(CommandError::NotSeparate);
        }
        let keys = self.sessions.publish_reusable_keys(moment.again())?;
        let shown = Shown {
            address: Address([0; 32]),
            at: moment.now,
            keys: keys.clone(),
        };
        let card = self.own.card(shown, moment.random);
        if card.is_some_and(|card| card.encode().len() > MAX_CARD) {
            self.sessions.withdraw_keys(&keys);
            return Err(CommandError::TooManyChanges);
        }
        self.close_address();
        self.is_public = true;
        let address = self.open_mailbox(None, None, &mut moment);
        let made_at = moment.now;
        if let Some(mailbox) = self.mailbox_mut(address) {
            let published = [Published { keys, made_at }].into();
            mailbox.listing = Some(Listing {
                published,
                ..Listing::default()
            });
        }
        for part in [Part::Keys, Part::Profile, Part::Public(address)] {
            self.unsaved.mark(part);
        }
        Ok(self.public(address))
    }

    /// Gives up the public address. Nobody can ask us there any more, once the relay knows it.
    pub fn close_address(&mut self) {
        for mailbox in &mut self.mailboxes {
            let Some(listing) = &mut mailbox.listing else {
                continue;
            };
            for published in listing.published.drain(..) {
                self.sessions.withdraw_keys(&published.keys);
            }
            mailbox.next_look = 0;
            self.unsaved.mark(Part::Public(mailbox.address));
            self.unsaved.mark(Part::Keys);
        }
    }

    #[must_use]
    pub fn public_address(&self) -> Option<OpenAddress> {
        self.mailboxes.iter().find_map(|mailbox| {
            let listing = mailbox.listing.as_ref()?;
            (!listing.is_given_up()).then(|| OpenAddress {
                public: self.public(mailbox.address),
                shown: listing.shown,
                refused: listing.refused,
                too_large: listing.too_large.is_some(),
            })
        })
    }

    /// How many given-up addresses the relay may still show, until it confirms that their cards are down.
    #[must_use]
    pub fn taking_down(&self) -> usize {
        let listings = self.mailboxes.iter().filter_map(|one| one.listing.as_ref());
        listings.filter(|listing| listing.is_given_up()).count()
    }

    /// How many sets of keys strangers could still use.
    #[must_use]
    pub fn key_sets(&self) -> usize {
        let listings = self.mailboxes.iter().filter_map(|one| one.listing.as_ref());
        listings.map(|listing| listing.published.len()).sum()
    }

    fn public(&self, address: Address) -> PublicAddress {
        PublicAddress {
            relay: self.profile.relay.clone(),
            address,
            account: self.own.id().clone(),
        }
    }

    pub(crate) fn mailbox_mut(&mut self, address: Address) -> Option<&mut Mailbox> {
        let mut mailboxes = self.mailboxes.iter_mut();
        mailboxes.find(|mailbox| mailbox.address == address)
    }

    /// Whether so many people wait for an answer that we do not look for more.
    pub(crate) fn has_enough_requests(&self) -> bool {
        let contacts = self.contacts.values();
        contacts.filter(|one| one.request.is_some()).count() >= MAX_REQUESTS
    }

    /// Replaces keys that are a week old, deletes older ones, and signs a card for the relay if it needs one.
    pub(crate) fn renew_keys(&mut self, moment: &mut Moment<'_>) {
        let now = moment.now;
        for mailbox in &mut self.mailboxes {
            let Some(listing) = &mut mailbox.listing else {
                continue;
            };
            if listing.is_due(now)
                && let Ok(keys) = self.sessions.publish_reusable_keys(moment.again())
            {
                listing.published.push(Published { keys, made_at: now });
                (listing.card, listing.shown) = (None, false);
                self.unsaved.mark(Part::Keys);
                self.unsaved.mark(Part::Public(mailbox.address));
            }
            let own = self.own.known();
            if let Some(latest) = listing.published.last()
                && listing.needs_card(own)
            {
                let shown = Shown {
                    address: mailbox.address,
                    at: now,
                    keys: latest.keys.clone(),
                };
                let card = self.own.card(shown, moment.random);
                let card = card.map(|card| card.encode());
                let fits = |card: &Vec<u8>| card.len() <= MAX_CARD;
                // Kept down rather than sent broken, and not signed again until the account changes.
                listing.too_large = card.as_ref().is_some_and(|card| !fits(card)).then_some(own);
                listing.card = card.filter(fits);
            }
        }
        self.delete_old_keys(now, None);
    }

    /// `empty` is a mailbox in which nothing is left.
    pub(crate) fn delete_old_keys(&mut self, now: u64, empty: Option<Address>) {
        for mailbox in &mut self.mailboxes {
            let Some(listing) = &mut mailbox.listing else {
                continue;
            };
            for keys in listing.take_old(now, empty == Some(mailbox.address)) {
                self.sessions.withdraw_keys(&keys);
                self.unsaved.mark(Part::Keys);
                self.unsaved.mark(Part::Public(mailbox.address));
            }
        }
    }

    /// The relay took the card, or took it down.
    pub(crate) fn card_shown(&mut self, address: Address) {
        let mailbox = self.mailbox_mut(address);
        let Some(listing) = mailbox.and_then(|mailbox| mailbox.listing.as_mut()) else {
            return;
        };
        if listing.is_given_up() {
            self.mailboxes.retain(|mailbox| mailbox.address != address);
            self.unsaved.mark(Part::Public(address));
        } else {
            (listing.shown, listing.refused, listing.card) = (true, false, None);
        }
    }

    /// The keys that strangers can use here, or `None` if this is not a public address.
    pub(crate) fn listed_keys(&self, address: Address) -> Option<Vec<Vec<u8>>> {
        let mut mailboxes = self.mailboxes.iter();
        let mailbox = mailboxes.find(|mailbox| mailbox.address == address)?;
        let published = mailbox.listing.as_ref()?.published.iter();
        Some(published.map(|one| one.keys.clone()).collect())
    }

    /// Someone asks us at the public address. Returns whether they are who they say.
    pub(crate) fn requested(
        &mut self,
        listed: &[Vec<u8>],
        from: Identity,
        hello: Hello,
        moment: &mut Moment<'_>,
    ) -> bool {
        let mut met = listed.iter().filter_map(|keys| {
            let account = self.met(from, &hello.account, keys, moment.now)?;
            Some((account, keys))
        });
        let Some((account, keys)) = met.next() else {
            return false;
        };
        self.unsaved.mark(Part::Contact(from));
        let id = account.id().clone();
        let (who, claimed) = (Who::Known(account), tidy(&hello.name));
        let known = self.contacts.get_mut(&from);
        if let Some(contact) = known.filter(|contact| contact.request.is_none()) {
            // They lost the chat, and had been accepted.
            (contact.destination, contact.who, contact.claimed) = (hello.to, who, claimed);
            // If this fails, the other person never sees us as confirmed.
            let _ = self.agree(from, &id, keys, moment);
            return true;
        }
        let mut contact = Contact::new(String::new(), self.mode, hello.to, who);
        contact.met = moment.now;
        (contact.claimed, contact.request) = (claimed, Some(keys.clone()));
        self.contacts.insert(from, contact);
        true
    }

    /// Shows our account to someone whom we accepted. Whoever asked at the public address first gets a mailbox
    /// that is only for them, and the name for this account.
    pub(crate) fn agree(
        &mut self,
        with: Identity,
        account: &PublicKey,
        keys: &[u8],
        moment: &mut Moment<'_>,
    ) -> Result<(), CommandError> {
        let mut mailboxes = self.mailboxes.iter();
        let theirs = mailboxes.find(|mailbox| mailbox.owner == Some(with));
        let theirs = theirs.map(|mailbox| mailbox.address);
        if !self.is_public {
            return self.show_account(with, account, keys, moment);
        }
        let reply_to = theirs.unwrap_or_else(|| self.open_mailbox(Some(with), None, moment));
        let hello = Body::Hello {
            name: String::new(),
            relay: self.profile.relay.clone(),
            reply_to,
            account: Vec::new(),
        };
        self.send(with, hello, moment)?;
        self.show_account(with, account, keys, moment)?;
        let name = self.profile.name.clone();
        if name.is_empty() {
            return Ok(());
        }
        self.tell_name(with, &name, moment.again())
    }
}
