// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What the answers of relays mean. See `work.rs` for what we asked.

use crate::client::Client;
use crate::contact::{Outgoing, State};
use crate::records::Part;
use alkanet_crypto_core::{Identity, Moment, Sessions};
use alkanet_envelope_core::{Address, EventId};
use alkanet_relays_core::{Refusal, Response};
use alkanet_routes_core::Mode;

/// Times in milliseconds.
const RETRY_AFTER: u64 = 5_000;
/// If the relay does not know what we want.
const ASK_AGAIN_AFTER: u64 = 600_000;
/// After each empty answer on a fast route, a mailbox waits twice as long, up to `LOOK_AGAIN_AT_MOST`. An idle
/// chat then costs a request every 30 s instead of every 2 s. Only an envelope from the same mailbox makes it
/// look quickly again: the relay saw that envelope anyway. Anything else, such as writing, would let relays
/// that work together match when we drop a message off with when we look more often.
const LOOK_AGAIN_AFTER: u64 = 2_000;
const LOOK_AGAIN_AT_MOST: u64 = 30_000;
/// Up to twice as long, by chance. Looking everywhere at the same moments would show the relay which
/// mailboxes belong together.
const LOOK_AGAIN_AFTER_TOR: u64 = 8_000;

impl<S: Sessions> Client<S> {
    pub(crate) fn mailbox_answered(
        &mut self,
        (address, mode): (Address, Mode),
        response: Option<Response>,
        mut moment: Moment<'_>,
    ) {
        let now = moment.now;
        let Some(mailbox) = self
            .mailboxes
            .iter_mut()
            .find(|known| known.address == address)
        else {
            return;
        };
        match response {
            Some(Response::Done) => mailbox.open = true,
            Some(Response::Empty) if mailbox.has_ended(now) => {
                // It exists, because we just looked into it.
                let _ = self.withdraw(address);
            }
            Some(Response::Empty) => {
                let is_public = mailbox.listing.is_some();
                mailbox.next_look = now
                    + match mode {
                        Mode::Fast => {
                            let wait = mailbox
                                .idle_wait
                                .clamp(LOOK_AGAIN_AFTER, LOOK_AGAIN_AT_MOST);
                            mailbox.idle_wait = (wait * 2).min(LOOK_AGAIN_AT_MOST);
                            wait
                        }
                        Mode::Private => {
                            let luck = u64::from(u16::from_be_bytes(moment.bytes()));
                            LOOK_AGAIN_AFTER_TOR + luck * LOOK_AGAIN_AFTER_TOR / u64::from(u16::MAX)
                        }
                    };
                if is_public {
                    self.delete_old_keys(now, Some(address));
                }
            }
            Some(Response::Envelope { number, envelope }) => {
                mailbox.done = Some(number);
                mailbox.idle_wait = 0;
                self.receive(address, &envelope, moment);
            }
            Some(Response::Refused(Refusal::NoAccess)) => {
                // The relay lost the mailbox, for example in a restart.
                mailbox.open = false;
                mailbox.done = None;
                if let Some(listing) = &mut mailbox.listing {
                    listing.shown = false;
                }
                mailbox.next_look = now + RETRY_AFTER;
            }
            Some(Response::Refused(_) | Response::Card { .. }) | None => {
                mailbox.next_look = now + RETRY_AFTER;
            }
        }
    }

    /// The relay was asked to show our card, or to take it down.
    pub(crate) fn card_answered(
        &mut self,
        address: Address,
        response: Option<&Response>,
        now: u64,
    ) {
        let Some(mailbox) = self.mailbox_mut(address) else {
            return;
        };
        let Some(listing) = &mut mailbox.listing else {
            return;
        };
        match response {
            Some(Response::Done) => self.card_shown(address),
            // The relay lost the mailbox, and the card with it.
            Some(Response::Refused(Refusal::NoAccess)) if listing.is_given_up() => {
                self.card_shown(address);
            }
            Some(Response::Refused(Refusal::NoAccess)) => mailbox.open = false,
            Some(Response::Refused(Refusal::Malformed)) => {
                listing.refused = true;
                mailbox.next_look = now + ASK_AGAIN_AFTER;
            }
            _ => mailbox.next_look = now + RETRY_AFTER,
        }
    }

    pub(crate) fn message_answered(
        &mut self,
        to: Identity,
        id: EventId,
        response: Option<&Response>,
        now: u64,
    ) {
        let Some(contact) = self.contacts.get_mut(&to) else {
            return;
        };
        let state = match response {
            Some(Response::Done) => State::Sent,
            Some(Response::Refused(Refusal::Expired | Refusal::Malformed)) => State::Failed,
            // Also when the mailbox is missing: its owner may not have been online yet.
            _ => {
                contact.next_try = now + RETRY_AFTER;
                return;
            }
        };
        let of = contact.outbox.iter().find(|(sealed, _)| sealed.id == id);
        let Some(of) = of.map(|(sealed, _)| sealed.of) else {
            return;
        };
        // A picture without one of its pieces is worth nothing, so the others are not sent any more.
        let is_done =
            |sealed: &Outgoing| sealed.id == id || (state == State::Failed && sealed.of == of);
        for (sealed, _) in contact.outbox.iter().filter(|(one, _)| is_done(one)) {
            self.unsaved.mark(Part::Outgoing(to, sealed.number));
        }
        contact.outbox.remove(is_done);
        if contact.outbox.iter().any(|(sealed, _)| sealed.of == of) {
            return;
        }
        if let Some(position) = contact.advance(of, state) {
            self.unsaved.mark(Part::Message(to, position));
        }
    }
}
