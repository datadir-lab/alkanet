// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Sends requests over the route that they name, and never over another one.

use alkanet_messaging_core::Request;
use alkanet_relays_core::MAX_MESSAGE;
use alkanet_routes_core::Mode;
use alkanet_routes_tor::{Tor, USUAL_PORT};
use std::env;

/// For a Tor program that listens elsewhere, such as the one in Tor Browser with 9150.
const PORT: &str = "ALKANET_TOR_PORT";

pub fn tor() -> Tor {
    let port = env::var(PORT).ok().and_then(|port| port.parse().ok());
    Tor::new(port.unwrap_or(USUAL_PORT))
}

pub fn send(request: &Request, tor: &Tor) -> Option<Vec<u8>> {
    let (relay, bytes) = (&request.relay, &request.bytes);
    match request.mode {
        Mode::Fast => alkanet_routes_direct::ask(relay, bytes, MAX_MESSAGE).ok(),
        Mode::Private => {
            let mut connection = tor.connect(relay, &request.lane.0).ok()?;
            alkanet_routes_direct::exchange(&mut connection, bytes, MAX_MESSAGE).ok()
        }
    }
}
