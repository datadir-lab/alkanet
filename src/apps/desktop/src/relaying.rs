// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Moving the private account to another relay. The public address keeps its own (ADR-0073).

use crate::errors::explain;
use crate::running::Running;
use alkanet_messaging_ui::{Moving, Relaying};
use alkanet_routes_core::Mode;

impl Relaying for Running {
    fn move_relay(&mut self, relay: &str) -> Result<(), String> {
        let moved = self
            .private
            .act(|client, moment| client.move_relay(relay, moment));
        moved.map_err(explain)
    }

    fn moving(&self) -> Option<Moving> {
        self.private.act(|client, _| {
            let moves = client.moves()?;
            let contacts = client.contacts();
            let name = |who| contacts.get(who).map(|contact| contact.name.clone());
            let waiting = moves.waiting.iter().filter_map(name).collect();
            Some(Moving {
                moved: moves.moved.len(),
                waiting,
            })
        })
    }

    fn could_be_private(&self) -> bool {
        self.private.act(|client, _| client.could_be_private())
    }

    fn uses_tor(&self) -> bool {
        self.private
            .act(|client, _| client.default_mode() == Mode::Private)
    }

    /// Going into Tor needs no question; leaving it does (T67).
    fn use_tor(&mut self) {
        self.private.act(|client, _| {
            client.set_default_mode(Mode::Private);
            let contacts: Vec<_> = client.contacts().keys().copied().collect();
            for contact in contacts {
                let _ = client.set_mode(contact, Mode::Private);
            }
        });
    }

    fn public_elsewhere(&self) -> bool {
        let Some(public) = &self.public else {
            return false;
        };
        let theirs = public.act(|client, _| client.profile().relay.clone());
        self.private
            .act(|client, _| client.profile().relay != theirs)
    }
}
