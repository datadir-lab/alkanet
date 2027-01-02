// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What the answers of relays mean. See `work.rs` for what we asked.

use crate::client::Client;
use crate::contact::{Outgoing, State};
use crate::devices::outgoing_part;
use crate::mailbox::Mailbox;
use crate::records::Part;
use alkanet_crypto_core::{Identity, Moment, Sessions};
use alkanet_envelope_core::{Address, EventId};
use alkanet_relays_core::{Refusal, Response};
use alkanet_routes_core::Mode;

/// Times in milliseconds.
const RETRY_AFTER: u64 = 5_000;
/// If the relay does not know what we want.
const ASK_AGAIN_AFTER: u64 = 600_000;
/// After an empty mailbox. Each further empty answer doubles the pause, up to the latest (ADR-0057).
const LOOK_AGAIN_AFTER: u64 = 2_000;
const LOOK_AT_LATEST_AFTER: u64 = 60_000;
/// Up to twice as long, by chance, at every step. Looking everywhere at the same moments would show the relay
/// which mailboxes belong together.
const LOOK_AGAIN_AFTER_TOR: u64 = 8_000;
const LOOK_AT_LATEST_AFTER_TOR: u64 = 120_000;
/// A reply may follow, so the pause stays short for a while before it grows.
const QUICK_AFTER_AN_ENVELOPE: u64 = 300_000;

/// The longest pause between two looks into a quiet mailbox, in milliseconds, with its part by chance
/// (ADR-0057). An envelope that lands in a quiet mailbox is looked for at the latest this long after the last
/// empty answer. Tests that wait for such an envelope derive their limit from it.
#[must_use]
pub const fn longest_pause(mode: Mode) -> u64 {
    match mode {
        Mode::Fast => LOOK_AT_LATEST_AFTER,
        Mode::Private => 2 * LOOK_AT_LATEST_AFTER_TOR,
    }
}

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
                let luck = if matches!(mode, Mode::Private) {
                    moment.bytes()
                } else {
                    [0; 2]
                };
                mailbox.next_look = now + pause_after_empty(mailbox, mode, now, luck);
                if is_public {
                    self.delete_old_keys(now, Some(address));
                }
            }
            Some(Response::Envelope { number, envelope }) => {
                // Only this mailbox starts fast again. Nothing that we do resets one, or a relay could link them.
                mailbox.empty_looks = 0;
                mailbox.quick_until = now + QUICK_AFTER_AN_ENVELOPE;
                mailbox.done = Some(number);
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
            Some(Response::Refused(_) | Response::Card { .. } | Response::Met) | None => {
                mailbox.next_look = now + RETRY_AFTER;
            }
        }
    }

    /// The relay was asked to show our card.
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
            // The address was given up while the card was on its way. It is shown now, so it has to come down.
            Some(Response::Done) if listing.is_given_up() => {
                (listing.card, listing.shown) = (None, false);
            }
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

    /// The relay was asked to take our card down. Only then is the mailbox of a given-up address deleted.
    pub(crate) fn take_down_answered(
        &mut self,
        address: Address,
        response: Option<&Response>,
        now: u64,
    ) {
        match response {
            // Without the mailbox, the relay has no card either.
            Some(Response::Done | Response::Refused(Refusal::NoAccess)) => self.card_shown(address),
            Some(_) | None => self.card_answered(address, response, now),
        }
    }

    pub(crate) fn message_answered(
        &mut self,
        to: Identity,
        id: EventId,
        response: Option<&Response>,
        now: u64,
    ) {
        let me = self.me();
        let own = self.own_devices.contains_key(&to);
        let Some(chat) = (if own { Some(me) } else { self.chat_of(to) }) else {
            return;
        };
        let lane = match self.own_devices.get_mut(&to) {
            Some(peer) => Some((&mut peer.outbox, &mut peer.next_try)),
            None => (self.contacts.get_mut(&chat)).and_then(|it| it.lane_mut(chat, to)),
        };
        let Some((outbox, next_try)) = lane else {
            return;
        };
        let state = match response {
            Some(Response::Done) => State::Sent,
            Some(Response::Refused(Refusal::Expired | Refusal::Malformed)) => State::Failed,
            // Also when the mailbox is missing: its owner may not have been online yet.
            _ => {
                *next_try = now + RETRY_AFTER;
                return;
            }
        };
        let of = outbox.iter().find(|(sealed, _)| sealed.id == id);
        let Some(of) = of.map(|(sealed, _)| sealed.of) else {
            return;
        };
        // A picture without one of its pieces is worth nothing, so the others are not sent any more.
        let is_done =
            |sealed: &Outgoing| sealed.id == id || (state == State::Failed && sealed.of == of);
        for (sealed, _) in outbox.iter().filter(|(one, _)| is_done(one)) {
            self.unsaved.mark(outgoing_part((chat, to), sealed.number));
        }
        outbox.remove(is_done);
        if outbox.iter().any(|(sealed, _)| sealed.of == of) {
            return;
        }
        let contact = self.contacts.get_mut(&chat).filter(|_| !own);
        if let Some(position) = contact.and_then(|contact| contact.advance(of, state)) {
            self.unsaved.mark(Part::Message(chat, position));
        }
    }
}

/// How long to wait after an empty answer: twice as long each time, up to the latest (ADR-0057).
fn pause_after_empty(mailbox: &mut Mailbox, mode: Mode, now: u64, luck: [u8; 2]) -> u64 {
    if now < mailbox.quick_until {
        mailbox.empty_looks = 0;
    }
    let steps = mailbox.empty_looks.min(20);
    mailbox.empty_looks = mailbox.empty_looks.saturating_add(1);
    let longer = |first: u64, latest: u64| first.saturating_mul(1 << steps).min(latest);
    match mode {
        Mode::Fast => longer(LOOK_AGAIN_AFTER, LOOK_AT_LATEST_AFTER),
        Mode::Private => {
            let pause = longer(LOOK_AGAIN_AFTER_TOR, LOOK_AT_LATEST_AFTER_TOR);
            pause + u64::from(u16::from_be_bytes(luck)) * pause / u64::from(u16::MAX)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{longest_pause, pause_after_empty};
    use crate::mailbox::Mailbox;
    use alkanet_envelope_core::Address;
    use alkanet_relays_core::Secret;
    use alkanet_routes_core::Mode;

    #[test]
    fn no_pause_is_longer_than_the_longest() {
        for mode in [Mode::Fast, Mode::Private] {
            let mut mailbox = Mailbox::new(Address([1; 32]), Secret([2; 32]), None, None);
            let mut longest = 0;
            for _ in 0..30 {
                longest = longest.max(pause_after_empty(&mut mailbox, mode, 0, [0xff; 2]));
            }
            assert_eq!(longest, longest_pause(mode), "ADR-0057: {mode:?}");
        }
    }
}
