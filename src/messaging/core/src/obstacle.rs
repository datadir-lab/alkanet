// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Relays that the mode of a chat cannot reach.

use crate::client::Client;
use alkanet_crypto_core::{Identity, Sessions};
use alkanet_routes_core::{Mode, address};

/// A relay that the mode of a chat cannot reach. In private mode, it needs an onion address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Obstacle {
    /// We cannot write.
    TheirRelay,
    /// We cannot receive.
    OurRelay,
}

impl<S: Sessions> Client<S> {
    /// Why nothing gets through to a contact, or from them, however long we wait.
    #[must_use]
    pub fn obstacle(&self, with: Identity) -> Option<Obstacle> {
        let contact = self.contacts.get(&with)?;
        let leads_to = |relay: &str| {
            let routes = [Mode::Fast, Mode::Private];
            let mut allowed = routes.iter().filter(|route| route.satisfies(contact.mode));
            allowed.any(|route| address(relay, *route).is_some())
        };
        let mut lanes = contact.lanes(with).filter_map(|lane| lane.destination);
        if !lanes.any(|destination| leads_to(&destination.relay)) {
            Some(Obstacle::TheirRelay)
        } else if !leads_to(&self.profile.relay) {
            Some(Obstacle::OurRelay)
        } else {
            None
        }
    }
}
