// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The steps of a call: an offer, ringing, a running call. Ringing and declining send nothing, so a caller
//! cannot learn whether a device is there.

use crate::RING_MS;
use crate::signals::{CallId, MEETING_TOKEN, Signal};
use alkanet_crypto_core::{CALL_SECRET, Side};
use core::fmt;
use zeroize::Zeroize;

/// Who sent an offer, as the chats know them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caller {
    /// Not an accepted contact (ADR-0030).
    Stranger,
    /// An accepted contact. Calls are off until the person allows them for this contact.
    Contact { calls_allowed: bool },
}

/// Our offer, until the other side answers or the time is over.
pub struct Calling {
    id: CallId,
    secret: [u8; CALL_SECRET],
    token: [u8; MEETING_TOKEN],
    since: u64,
}

/// An offer that may ring here. Nothing has been sent back.
pub struct Ringing {
    id: CallId,
    secret: [u8; CALL_SECRET],
    token: [u8; MEETING_TOKEN],
}

/// What both sides need once a call runs: the two secrets for the keys, and the token for the relay. The
/// secrets are erased from memory when it is dropped.
pub struct Running {
    pub id: CallId,
    pub side: Side,
    pub offer: [u8; CALL_SECRET],
    pub answer: [u8; CALL_SECRET],
    pub token: [u8; MEETING_TOKEN],
}

impl Calling {
    /// A new call. `id`, `secret` and `token` are fresh random bytes, `now` is in milliseconds.
    #[must_use]
    pub fn start(
        id: CallId,
        secret: [u8; CALL_SECRET],
        token: [u8; MEETING_TOKEN],
        now: u64,
    ) -> (Self, Signal) {
        let offer = Signal::Offer { id, secret, token };
        let calling = Self {
            id,
            secret,
            token,
            since: now,
        };
        (calling, offer)
    }

    /// The call runs if this is the answer to it. Only the first answer counts: the caller drops this
    /// [`Calling`] once it runs.
    ///
    /// # Errors
    /// Returns the offer unchanged if this is no answer to it.
    pub fn answered(self, signal: &Signal) -> Result<Running, Self> {
        match signal {
            Signal::Answer { id, secret } if *id == self.id => Ok(Running {
                id: self.id,
                side: Side::Caller,
                offer: self.secret,
                answer: *secret,
                token: self.token,
            }),
            _ => Err(self),
        }
    }

    /// Whether nobody answered in time. Then the caller sends [`Signal::HangUp`] and stops.
    #[must_use]
    pub fn is_over(&self, now: u64) -> bool {
        now.saturating_sub(self.since) >= RING_MS
    }
}

/// Whether an offer may ring. It returns `None` for anyone who is not an allowed contact, and for any signal
/// that is not an offer: the screen shows nothing and nothing is sent back.
#[must_use]
pub fn admit(signal: &Signal, from: Caller) -> Option<Ringing> {
    let Signal::Offer { id, secret, token } = signal else {
        return None;
    };
    (from
        == Caller::Contact {
            calls_allowed: true,
        })
    .then_some(Ringing {
        id: *id,
        secret: *secret,
        token: *token,
    })
}

impl Ringing {
    /// The call that rings.
    #[must_use]
    pub fn id(&self) -> CallId {
        self.id
    }

    /// The person accepted. `secret` is fresh random bytes. The answer goes back through the chat.
    #[must_use]
    pub fn accept(self, secret: [u8; CALL_SECRET]) -> (Running, Signal) {
        let answer = Signal::Answer {
            id: self.id,
            secret,
        };
        let running = Running {
            id: self.id,
            side: Side::Callee,
            offer: self.secret,
            answer: secret,
            token: self.token,
        };
        (running, answer)
    }

    /// The person declined, or let it ring. Nothing is sent: it looks the same as not being there.
    pub fn decline(self) {}
}

impl fmt::Debug for Running {
    /// Shows no secret.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Running({:?}, ..)", self.side)
    }
}

impl Drop for Calling {
    fn drop(&mut self) {
        self.secret.zeroize();
        self.token.zeroize();
    }
}

impl Drop for Ringing {
    fn drop(&mut self) {
        self.secret.zeroize();
        self.token.zeroize();
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.offer.zeroize();
        self.answer.zeroize();
        self.token.zeroize();
    }
}
