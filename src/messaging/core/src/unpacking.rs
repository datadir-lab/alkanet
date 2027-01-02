// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Takes messages out of what says how they are meant.

use crate::client::Client;
use alkanet_crypto_core::{Identity, Moment, Sessions};
use alkanet_envelope_core::{Address, Body, Event, Life};

/// What was around a message.
#[derive(Default)]
struct Wraps {
    life: Option<Life>,
    is_once: bool,
    is_forwarded: bool,
    is_update: bool,
}

/// The format does not allow the same one twice, so this ends.
fn unwrap(mut body: Body) -> (Wraps, Body) {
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
            Body::Update(body) => {
                wraps.is_update = true;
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
        if wraps.is_update && !self.wants_update(from) {
            return;
        }
        // A part is never wrapped. A whole goes on as if it had arrived in one event.
        let Some(body) = self.joined(from, body, moment.now) else {
            return;
        };
        let of = match &body {
            Body::Piece { of, .. } => *of,
            _ => event.id,
        };
        let at = event.at;
        self.happened(address, from, Event { body, ..event }, moment);
        if wraps.is_update {
            self.limit_update(from, of, at, moment.now);
        }
        if wraps.is_once {
            self.limit_to_once(from, of);
        }
        if wraps.is_forwarded {
            self.mark_forwarded(from, of);
        }
        if let Some(life) = wraps.life {
            self.limit(from, of, life, moment.now);
        }
    }
}
