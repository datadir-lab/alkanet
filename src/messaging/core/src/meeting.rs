// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! People show each other their accounts, when a chat starts.

use crate::client::{Client, CommandError};
use crate::contact::{Contact, Destination};
use crate::lists::Change;
use crate::names::tidy;
use crate::records::Part;
use crate::who::{NOBODY, Who};
use alkanet_crypto_core::{Identity, Moment, PublicKey, Sessions};
use alkanet_envelope_core::{Address, Body};
use alkanet_identity_core::{Account, Introduction, Meeting, News, Refused};
use alloc::string::String;
use alloc::vec::Vec;

/// What a contact's proof told us.
enum Learned {
    /// The first account in a chat from before there were accounts.
    Earlier,
    /// The account that the invite named.
    First,
    /// News about an account that we knew.
    News(News),
}

/// The first message from someone.
pub struct Hello {
    /// What they call themselves.
    pub name: String,
    pub to: Destination,
    /// An encoded [`Introduction`].
    pub account: Vec<u8>,
}

impl Hello {
    /// Gives anything else back.
    pub fn read(body: Body) -> Result<Self, Body> {
        match body {
            Body::Hello {
                name,
                relay,
                reply_to: address,
                account,
            } => {
                let to = Destination { relay, address };
                Ok(Self { name, to, account })
            }
            other => Err(other),
        }
    }
}

impl<S: Sessions> Client<S> {
    /// Someone used our invite or public address, or a contact moved to another mailbox. Returns whether a new
    /// session with them counts.
    pub(crate) fn introduced(
        &mut self,
        address: Address,
        from: Identity,
        hello: Hello,
        moment: &mut Moment<'_>,
    ) -> bool {
        if let Some(keys) = self.listed_keys(address) {
            return self.requested(&keys, from, hello, moment);
        }
        let mut mailboxes = self.mailboxes.iter();
        let mailbox = mailboxes.find(|mailbox| mailbox.address == address);
        let Some(offer) = mailbox.and_then(|mailbox| mailbox.offer.clone()) else {
            if let Some(contact) = self.contacts.get_mut(&from) {
                contact.destination = hello.to;
                contact.asked = false;
                self.unsaved.mark(Part::Contact(from));
            }
            return false;
        };
        let Some(account) = self.met(from, &hello.account, &offer.keys, moment.now) else {
            return false;
        };
        let id = account.id().clone();
        self.take_mailbox(address, from);
        self.unsaved.mark(Part::Contact(from));
        let (who, claimed) = (Who::Known(account), tidy(&hello.name));
        let known = self.contacts.get_mut(&from);
        if let Some(contact) = known.filter(|contact| contact.request.is_none()) {
            (contact.destination, contact.who, contact.claimed) = (hello.to, who, claimed);
            // If this fails, the other person never sees us as confirmed.
            let _ = self.show_account(from, &id, &offer.keys, moment);
            return true;
        }
        let mut contact = Contact::new(offer.name, self.mode, hello.to, who);
        contact.met = moment.now;
        (contact.claimed, contact.request) = (claimed, Some(offer.keys));
        contact.introduced_by = offer.introduced_by;
        self.contacts.insert(from, contact);
        true
    }

    /// Checks someone who used the invite with these keys.
    pub(crate) fn met(
        &self,
        with: Identity,
        shown: &[u8],
        keys: &[u8],
        now: u64,
    ) -> Option<Account> {
        let introduction = Introduction::decode(shown).ok()?;
        // Invites from before there were accounts have no keys saved.
        let allowed = !keys.is_empty() && !self.is_known(introduction.proof.account()?, with);
        let known_before = self.contacts.get(&with);
        let meeting = Meeting {
            me: self.own.id(),
            keys,
            with,
            expected: known_before.and_then(|contact| contact.who.account()),
        };
        let checked = introduction.check(&meeting, now, &self.sessions);
        checked.ok().filter(|_| allowed)
    }

    /// Whether this is our own account, or that of a contact other than `except`.
    pub(crate) fn is_known(&self, account: &PublicKey, except: Identity) -> bool {
        let mut others = self.contacts.iter().filter(|(with, _)| **with != except);
        account == self.own.id() || others.any(|(_, other)| other.who.account() == Some(account))
    }

    fn take_mailbox(&mut self, address: Address, owner: Identity) {
        let mut mailboxes = self.mailboxes.iter_mut();
        if let Some(mailbox) = mailboxes.find(|mailbox| mailbox.address == address) {
            self.unsaved.mark(Part::Mailbox(mailbox.owner, address));
            mailbox.owner = Some(owner);
            mailbox.offer = None;
            self.unsaved.mark(Part::Mailbox(mailbox.owner, address));
        }
    }

    /// A contact shows their account, or news about it.
    pub(crate) fn account_shown(&mut self, from: Identity, shown: &[u8], moment: &mut Moment<'_>) {
        let result = self.learn_account(from, shown, moment.now);
        self.unsaved.mark(Part::Contact(from));
        let line = match &result {
            Ok(Learned::News(news)) => Change::from_news(news),
            Err(Refused::Conflict) => Some(Change::Conflict),
            _ => None,
        };
        if let Some((contact, change)) = self.contacts.get_mut(&from).zip(line) {
            contact.add_line(moment.now, change);
        }
        match result {
            Err(Refused::Invalid) => self.unreadable(Some(from)),
            // They may have shown it before our app knew accounts. Ours may be new to them as well.
            Ok(Learned::Earlier) => drop(self.show_account(from, &NOBODY, &[], moment)),
            _ => {}
        }
    }

    fn learn_account(
        &mut self,
        from: Identity,
        shown: &[u8],
        now: u64,
    ) -> Result<Learned, Refused> {
        let shown = Introduction::decode(shown).map_err(|_| Refused::Invalid)?;
        // An account that we know is checked from its own id, so a partial proof can be learned (ADR-0075).
        if let Some(Who::Known(account)) =
            self.contacts.get_mut(&from).map(|contact| &mut contact.who)
        {
            return account
                .learn(shown.proof, now, &self.sessions)
                .map(Learned::News);
        }
        let id = shown.proof.account().ok_or(Refused::Invalid)?;
        if self.is_known(id, from) {
            return Err(Refused::Invalid);
        }
        let contact = self.contacts.get_mut(&from).ok_or(Refused::Invalid)?;
        let meeting = contact.who.meeting(self.own.id(), from);
        let meeting = meeting.ok_or(Refused::Invalid)?;
        let account = shown.check(&meeting, now, &self.sessions)?;
        let earlier = matches!(contact.who, Who::Earlier);
        contact.who = Who::Known(account);
        Ok(if earlier {
            Learned::Earlier
        } else {
            Learned::First
        })
    }

    pub(crate) fn show_account(
        &mut self,
        with: Identity,
        account: &PublicKey,
        keys: &[u8],
        moment: &mut Moment<'_>,
    ) -> Result<(), CommandError> {
        let Some(introduction) = self.own.introduce(account, keys, moment.random) else {
            return Err(CommandError::NotPossible);
        };
        let body = Body::Account(introduction.encode());
        self.send_whole(with, &body, moment).map(drop)
    }

    /// Shows a contact who knows our terms up to term `known` only the terms after it, and our list. After 0, the
    /// whole chain.
    pub(crate) fn show_account_since(
        &mut self,
        with: Identity,
        known: u64,
        moment: &mut Moment<'_>,
    ) -> Result<(), CommandError> {
        let Some(introduction) = self.own.introduce_since(known, moment.random) else {
            return Err(CommandError::NotPossible);
        };
        let body = Body::Account(introduction.encode());
        self.send_whole(with, &body, moment).map(drop)
    }
}
