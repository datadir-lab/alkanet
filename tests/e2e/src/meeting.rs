// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! How people in a simulated world become contacts.

use crate::online::NAMES;
use crate::world::World;
use alkanet_messaging_core::Standing;
use test_support::network::Node;

impl World {
    /// `host` invites `guest`, who accepts. Returns when both know each other.
    ///
    /// # Panics
    /// If that does not happen.
    pub fn introduce(&mut self, host: Node, guest: Node) {
        let now = self.now();
        let invite = self
            .person(host)
            .act(now, |client, moment| client.invite("Guest", moment));
        let invite = invite.expect("invites can be made");
        let accepted = self
            .person(guest)
            .act(now, |client, moment| client.accept(&invite, NAMES, moment));
        accepted.expect("the invite is new");
        let (host_id, guest_id) = (self.person(host).me(), self.person(guest).me());
        self.allow(host, guest);
        self.run_until("both know each other", |world| {
            world.standing(host, guest_id) == Some(Standing::Confirmed)
                && world.standing(guest, host_id) == Some(Standing::Confirmed)
        });
    }

    /// Waits until `guest` has used an invite of `host`, who then agrees.
    ///
    /// # Panics
    /// If that does not happen.
    pub fn allow(&mut self, host: Node, guest: Node) {
        let guest = self.person(guest).me();
        self.run_until("the invite was used", |world| {
            world.standing(host, guest) == Some(Standing::Requested)
        });
        let now = self.now();
        let allowed = self
            .person(host)
            .act(now, |client, moment| client.allow(guest, moment));
        allowed.expect("they wait for it");
    }
}
