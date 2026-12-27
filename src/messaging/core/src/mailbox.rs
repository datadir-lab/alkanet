// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Our mailboxes at a relay.

use alkanet_crypto_core::Identity;
use alkanet_envelope_core::Address;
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
}

/// A place where one contact, or whoever uses an invite, leaves messages for us.
#[derive(Debug)]
pub struct Mailbox {
    pub address: Address,
    pub secret: Secret,
    pub owner: Option<Identity>,
    /// Set exactly as long as there is no owner.
    pub offer: Option<Offer>,
    pub open: bool,
    pub done: Option<u64>,
    pub next_look: u64,
}

impl Mailbox {
    pub const fn new(
        address: Address,
        secret: Secret,
        owner: Option<Identity>,
        offer: Option<Offer>,
    ) -> Self {
        Self {
            address,
            secret,
            owner,
            offer,
            open: false,
            done: None,
            next_look: 0,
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
