// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Takes messages out of what says how they are meant.

use crate::client::Client;
use alkanet_crypto_core::{Identity, Moment, Sessions};
use alkanet_envelope_core::{Address, Body, Event, Life};

/// What was around a message.
#[derive(Default)]
pub struct Wraps {
    pub life: Option<Life>,
    pub is_once: bool,
    pub is_forwarded: bool,
}

/// The format does not allow the same one twice, so this ends.
pub fn unwrap(mut body: Body) -> (Wraps, Body) {
    let mut wraps = Wraps::default();
    loop {
        body = match body {
            Body::Brief { life, body } => {
                wraps.life = Some(life);
                *body
            }
            Body::Once(body) => {
                wraps.is_once = true;
                *body
            }
            Body::Forwarded(body) => {
                wraps.is_forwarded = true;
                *body
            }
            body => return (wraps, body),
        };
    }
}

impl<S: Sessions> Client<S> {
    pub(crate) fn unpack(
        &mut self,
        address: Address,
        from: Identity,
        event: Event,
        moment: &mut Moment<'_>,
    ) {
        let (wraps, body) = unwrap(event.body);
        // A part is never wrapped. A whole goes on as if it had arrived in one event.
        let Some(body) = self.joined(from, body, moment.now) else {
            return;
        };
        // Only our own devices may tell us about contacts, also in parts.
        if matches!(body, Body::Between(_)) {
            return self.unreadable(Some(from));
        }
        let of = match &body {
            Body::Piece { of, .. } => *of,
            _ => event.id,
        };
        self.happened(address, from, Event { body, ..event }, moment);
        if wraps.is_once {
            self.limit_to_once(from, of);
        }
        if wraps.is_forwarded {
            self.mark_forwarded(from, of);
        }
        if let Some(life) = wraps.life {
            self.limit(from, of, life, moment.now);
        }
        self.noted_early(from, of);
    }
}
