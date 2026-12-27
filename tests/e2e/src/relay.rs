// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A relay in memory, with its key.

use alkanet_crypto_core::RequestSealer;
use alkanet_crypto_signal::{RelayIdentity, Requests, SystemRandom};
use alkanet_relays_core::{Limits, Mailboxes, Request};
use alkanet_routes_core::{Mode, with_key};
use std::sync::{Arc, Mutex, PoisonError};
use test_support::network::Node;

/// All copies are the same relay.
#[derive(Clone)]
pub struct Relay {
    identity: Arc<RelayIdentity>,
    mailboxes: Arc<Mutex<Mailboxes>>,
}

impl Default for Relay {
    fn default() -> Self {
        Self {
            identity: Arc::new(RelayIdentity::create(&mut SystemRandom)),
            mailboxes: Arc::new(Mutex::new(Mailboxes::new(Limits::default()))),
        }
    }
}

impl Relay {
    /// What people enter to use this relay.
    #[must_use]
    pub fn address(&self, hosts: &str) -> String {
        with_key(hosts, self.identity.public().0)
    }

    /// Loses all mailboxes, but not the key, as in a restart.
    pub fn restart(&self) {
        let mut mailboxes = self
            .mailboxes
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *mailboxes = Mailboxes::new(Limits::default());
    }

    /// Answers a request, or nothing if it was not made for this relay. `seen` gets what the relay can read:
    /// the request and the response.
    pub fn answer_and_show(
        &self,
        sealed: &[u8],
        now: u64,
        mut seen: impl FnMut(&[u8]),
    ) -> Option<Vec<u8>> {
        let answer = self.identity.answer(sealed, &mut SystemRandom, |request| {
            let mut mailboxes = self
                .mailboxes
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let response = mailboxes.answer(request, now);
            seen(request);
            seen(&response);
            response
        });
        answer.ok()
    }

    #[must_use]
    pub fn answer(&self, sealed: &[u8], now: u64) -> Option<Vec<u8>> {
        self.answer_and_show(sealed, now, |_| {})
    }

    /// Encrypts a request that no app would make, such as a forged one.
    ///
    /// # Panics
    /// Never, because the key of this relay is good.
    #[must_use]
    pub fn seal(&self, request: &Request) -> Vec<u8> {
        let key = self.identity.public();
        let sealed = Requests.seal_request(key, &request.encode(), &mut SystemRandom);
        sealed.expect("the key is good").0
    }
}

/// A direct and an onion address, both with the number of the node.
#[must_use]
pub fn relay_hosts(relay: Node) -> String {
    let digits = relay.0.to_string();
    let letters = digits.bytes().map(|digit| char::from(digit - b'0' + b'a'));
    let onion: String = letters.chain(std::iter::repeat('z')).take(56).collect();
    format!("{}:1,{onion}.onion:1", relay.0)
}

/// The node that an address belongs to.
///
/// # Panics
/// If the address does not belong to the route.
#[must_use]
pub fn relay_at(address: &str, route: Mode) -> Node {
    let onion = address.strip_suffix(".onion:1");
    assert_eq!(onion.is_some(), route == Mode::Private, "{address}");
    let digits: String = match onion {
        Some(onion) => {
            let letters = onion.bytes().take_while(|letter| *letter != b'z');
            letters
                .map(|letter| char::from(letter - b'a' + b'0'))
                .collect()
        }
        None => address.trim_end_matches(":1").to_owned(),
    };
    Node(digits.parse().expect("relays are named by node"))
}
