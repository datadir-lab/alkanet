// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! When there is work again without a command or an answer. See `work.rs` for the work.

use crate::client::Client;
use crate::contact::Message;
use alkanet_crypto_core::Sessions;
use alkanet_routes_core::Mode;

impl<S: Sessions> Client<S> {
    /// The first moment at which [`Client::due`] may have something to do with these routes, or `None` if it has
    /// nothing to do until a command or an answer.
    ///
    /// Before this moment, `due` returns no requests and changes nothing: it leaves nothing unsaved and uses no
    /// randomness. The moment may be too early, never too late. This holds for clocks that go forward from the
    /// times the client was given. Ask again after `due`, a command or an answer, and when the routes change.
    #[must_use]
    pub fn next_due(&self, routes: &[Mode]) -> Option<u64> {
        let timers = [
            self.first_give_up(),
            self.first_end(),
            self.first_receipts(),
            self.first_keys(),
            self.first_sharing(),
        ];
        let mut first = timers.into_iter().flatten().min();
        self.planned(routes, &mut |at| {
            first = Some(first.map_or(at, |first| first.min(at)));
            false
        });
        first
    }

    /// When the first message is erased because its time is over.
    fn first_end(&self) -> Option<u64> {
        let messages = self.contacts.values().flat_map(|contact| &contact.messages);
        messages.filter_map(Message::erased_at).min()
    }

    /// When the first contact is told that messages arrived.
    fn first_receipts(&self) -> Option<u64> {
        let contacts = self.contacts.values();
        contacts
            .filter_map(|contact| contact.receipts.due_at())
            .min()
    }

    /// When keys of a public address are replaced or deleted, or a card is signed for the relay (at once).
    fn first_keys(&self) -> Option<u64> {
        let listings = self.mailboxes.iter().filter_map(|one| one.listing.as_ref());
        let moments = listings.map(|listing| {
            let card = listing.card.is_none() && !listing.shown && !listing.is_given_up();
            let card = card.then_some(0);
            [listing.renewed_at(), listing.old_at(), card]
        });
        moments.flatten().flatten().min()
    }
}
