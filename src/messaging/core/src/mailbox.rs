// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Our mailboxes at a relay.

use crate::introducing::{read_introducer, write_introducer};
use crate::listing::Listing;
use crate::records::{self, Part};
use alkanet_crypto_core::Identity;
use alkanet_envelope_core::{Address, FormatError, Reader, Writer};
use alkanet_relays_core::{Request as RelayRequest, Secret};
use alloc::string::String;
use alloc::vec::Vec;

/// What an invite needs until someone uses it.
#[derive(Clone, Debug)]
pub struct Offer {
    /// What we call the person it is for.
    pub name: String,
    /// The public keys in the invite. Whoever uses it has to sign them.
    pub keys: Vec<u8>,
    pub expires_at: u64,
    /// Someone sent something else than a request. Nobody can use the invite any more.
    pub spoiled: bool,
    /// Who suggested to meet this person.
    pub introduced_by: Option<Identity>,
}

/// A place where one contact, or whoever uses an invite, leaves messages for us.
#[derive(Debug)]
pub struct Mailbox {
    pub address: Address,
    /// The relay that keeps it, with its key. Saved apart, in `moving.rs`, only if it is not our relay.
    pub relay: String,
    pub secret: Secret,
    pub owner: Option<Identity>,
    /// Set as long as there is no owner, unless this is for a public address.
    pub offer: Option<Offer>,
    /// Set if this is for a public address.
    pub listing: Option<Listing>,
    pub open: bool,
    pub done: Option<u64>,
    pub next_look: u64,
    /// Empty answers since the last envelope. Not saved: after a start, every mailbox is looked into soon.
    pub empty_looks: u32,
    /// Until then, pauses stay short, because a reply may come. Not saved either.
    pub quick_until: u64,
}

impl Mailbox {
    pub fn new(
        (address, relay): (Address, String),
        secret: Secret,
        owner: Option<Identity>,
        offer: Option<Offer>,
    ) -> Self {
        Self {
            address,
            relay,
            secret,
            owner,
            offer,
            listing: None,
            open: false,
            done: None,
            next_look: 0,
            empty_looks: 0,
            quick_until: 0,
        }
    }

    /// Whether this belongs to an invite that is too old. It is looked into once more, because someone may have
    /// used the invite in time while we were away.
    pub fn has_ended(&self, now: u64) -> bool {
        let offer = self.offer.as_ref();
        offer.is_some_and(|offer| offer.expires_at <= now)
    }

    /// Whether we stay away. Whoever writes to it could otherwise see from the free space that we were there.
    pub fn is_spoiled(&self) -> bool {
        self.offer.as_ref().is_some_and(|offer| offer.spoiled)
    }

    pub fn part(&self) -> Part {
        match self.listing {
            Some(_) => Part::Public(self.address),
            None => Part::Mailbox(self.owner, self.address),
        }
    }

    pub fn request(&self) -> Vec<u8> {
        let (address, secret) = (self.address, self.secret);
        if self.open {
            RelayRequest::Next {
                address,
                secret,
                done: self.done,
            }
            .encode()
        } else {
            RelayRequest::Open { address, secret }.encode()
        }
    }
}

impl Mailbox {
    pub fn write(&self) -> Writer {
        let writer = records::write().fixed(&self.secret.0);
        if let Some(listing) = &self.listing {
            return listing.write(writer);
        }
        let Some(offer) = &self.offer else {
            return writer;
        };
        let writer = writer.sized(&offer.keys).number(offer.expires_at);
        let writer = writer
            .sized(offer.name.as_bytes())
            .byte(offer.spoiled.into());
        write_introducer(offer.introduced_by, writer)
    }
}

impl Offer {
    /// Older invites had no keys here, or no end and no name. They do not work any more, and end at once.
    pub fn read(value: &mut Reader<'_>) -> Result<Self, FormatError> {
        let mut offer = Self {
            name: String::new(),
            keys: Vec::new(),
            expires_at: 0,
            spoiled: false,
            introduced_by: None,
        };
        if !value.is_empty() {
            offer.keys = value.sized()?.to_vec();
        }
        if !value.is_empty() {
            offer.expires_at = value.number()?;
            offer.name = value.text()?;
        }
        if !value.is_empty() {
            offer.spoiled = value.byte()? != 0;
        }
        offer.introduced_by = read_introducer(value)?;
        Ok(offer)
    }
}
