// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Asking someone at their public address. See ADR-0038.

use crate::client::{Client, CommandError};
use crate::inviting::Names;
use crate::names::tidy;
use crate::records::{self, Part};
use alkanet_crypto_core::{Moment, Sessions};
use alkanet_envelope_core::{Address, FormatError, Reader, Writer};
use alkanet_identity_core::{Card, Invite, PublicAddress, Refused};
use alkanet_relays_core::{Refusal, Response};
use alkanet_routes_core::{Mode, address};
use alloc::string::String;
use alloc::vec::Vec;

/// In milliseconds.
const RETRY_AFTER: u64 = 5_000;
/// If the relay answered, but had nothing useful. Each time twice as long, because someone may ask a moment before
/// the address is ready, or keep a wrong one for months.
const LOOK_AGAIN_AFTER: u64 = 2_000;
const LOOK_AGAIN_AT_LATEST_AFTER: u64 = 600_000;

/// Why nobody is found at a public address. We keep looking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// The relay knows no such address. It was given up, or its owner has not been there for long.
    Missing,
    /// The relay shows a card that is not from the owner of this address.
    False,
    /// The relay shows a card that is too old.
    Outdated,
    /// The relay cannot be reached with the protection that we chose.
    Unreachable,
}

#[derive(Debug)]
pub struct Search {
    pub public: PublicAddress,
    /// What we call them.
    name: String,
    /// What we tell them about ourselves.
    ours: String,
    trouble: Option<Trouble>,
    /// How often the relay had nothing useful.
    failed: u32,
    pub next_try: u64,
}

/// Someone whom we have not found yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Searched {
    pub address: Address,
    /// What we call them.
    pub name: String,
    pub trouble: Option<Trouble>,
}

impl Search {
    pub fn write(&self) -> Writer {
        records::write()
            .sized(self.public.to_text().as_bytes())
            .sized(self.name.as_bytes())
            .sized(self.ours.as_bytes())
    }

    pub fn read(value: &mut Reader<'_>) -> Result<Self, FormatError> {
        Ok(Self {
            public: PublicAddress::from_text(&value.text()?)?,
            name: value.text()?,
            ours: value.text()?,
            trouble: None,
            failed: 0,
            next_try: 0,
        })
    }
}

impl<S: Sessions> Client<S> {
    /// Looks for the owner of a public address, and asks them to accept us. They become a contact once found,
    /// and we can write when they have accepted.
    ///
    /// # Errors
    /// If we know them or look for them already, or it is our own address.
    pub fn search(&mut self, public: &PublicAddress, names: Names<'_>) -> Result<(), CommandError> {
        let mut others = self.contacts.values();
        let is_known = public.account == *self.own.id()
            || others.any(|contact| contact.account() == Some(&public.account))
            || self.searches.iter().any(|one| one.public == *public);
        if is_known {
            return Err(CommandError::AlreadyKnown);
        }
        self.searches.push(Search {
            public: public.clone(),
            name: tidy(names.theirs),
            ours: tidy(names.ours),
            trouble: None,
            failed: 0,
            next_try: 0,
        });
        self.unsaved.mark(Part::Search(public.address));
        Ok(())
    }

    #[must_use]
    pub fn searches(&self) -> Vec<Searched> {
        let searched = |search: &Search| {
            let routes = [Mode::Fast, Mode::Private].into_iter();
            let mut routes = routes.filter(|route| route.satisfies(self.mode));
            let can_be_reached = routes.any(|route| address(&search.public.relay, route).is_some());
            Searched {
                address: search.public.address,
                name: search.name.clone(),
                trouble: if can_be_reached {
                    search.trouble
                } else {
                    Some(Trouble::Unreachable)
                },
            }
        };
        self.searches.iter().map(searched).collect()
    }

    /// Stops looking for someone.
    pub fn stop_search(&mut self, address: Address) {
        self.searches
            .retain(|search| search.public.address != address);
        self.unsaved.mark(Part::Search(address));
    }

    pub(crate) fn search_answered(
        &mut self,
        address: Address,
        response: Option<Response>,
        moment: Moment<'_>,
    ) {
        let now = moment.now;
        let mut searches = self.searches.iter();
        let Some(index) = searches.position(|search| search.public.address == address) else {
            return;
        };
        let trouble = match response {
            Some(Response::Card { card }) => match self.found(index, &card, moment) {
                Ok(()) => return self.stop_search(address),
                Err(Refused::Old) => Some(Trouble::Outdated),
                Err(_) => Some(Trouble::False),
            },
            Some(Response::Refused(Refusal::NoAccess | Refusal::Malformed)) => {
                Some(Trouble::Missing)
            }
            _ => None,
        };
        if let Some(search) = self.searches.get_mut(index) {
            let longer = LOOK_AGAIN_AFTER.saturating_mul(1 << search.failed.min(20));
            let longer = longer.min(LOOK_AGAIN_AT_LATEST_AFTER);
            search.next_try = now + trouble.map_or(RETRY_AFTER, |_| longer);
            search.failed += u32::from(trouble.is_some());
            search.trouble = trouble.or(search.trouble);
        }
    }

    /// Checks the card, and asks its owner.
    fn found(&mut self, index: usize, card: &[u8], moment: Moment<'_>) -> Result<(), Refused> {
        let search = self.searches.get(index).ok_or(Refused::Invalid)?;
        let card = Card::decode(card).map_err(|_| Refused::Invalid)?;
        let owner = self.sessions.owner(&card.shown.keys);
        let owner = owner.map_err(|_| Refused::Invalid)?;
        let public = &search.public;
        let keys = card.check(public, owner, moment.now, &self.sessions)?;
        let invite = Invite {
            relay: public.relay.clone(),
            address: public.address,
            keys,
            account: public.account.clone(),
            expires_at: u64::MAX,
        };
        let (theirs, ours) = (search.name.clone(), search.ours.clone());
        let names = Names {
            theirs: &theirs,
            ours: &ours,
        };
        let asked = self.accept(&invite, names, moment);
        let asked = asked.map_err(|_| Refused::Invalid)?;
        if let Some(contact) = self.contacts.get_mut(&asked) {
            contact.asked = true;
        }
        Ok(())
    }
}
