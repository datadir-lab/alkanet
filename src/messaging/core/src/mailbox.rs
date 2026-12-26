// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Our mailboxes at a relay.

use alkanet_crypto_core::Identity;
use alkanet_envelope_core::Address;
use alkanet_relays_core::{Request as RelayRequest, Secret};
use alloc::vec::Vec;

/// A place where one contact, or whoever uses an invite, leaves messages for us.
#[derive(Debug)]
pub struct Mailbox {
    pub address: Address,
    pub secret: Secret,
    pub owner: Option<Identity>,
    /// The public keys of the invite, until someone uses it. Whoever does has to sign them.
    pub invite: Vec<u8>,
    pub open: bool,
    pub done: Option<u64>,
    pub next_look: u64,
}

impl Mailbox {
    pub const fn new(
        address: Address,
        secret: Secret,
        owner: Option<Identity>,
        invite: Vec<u8>,
    ) -> Self {
        Self {
            address,
            secret,
            owner,
            invite,
            open: false,
            done: None,
            next_look: 0,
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
