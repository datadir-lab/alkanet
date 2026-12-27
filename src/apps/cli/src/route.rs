// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Sends requests over the route that they name, and never over another one.

use alkanet_crypto_signal::sha256;
use alkanet_messaging_core::Request;
use alkanet_messaging_disk::holds_exactly;
use alkanet_relays_core::MAX_MESSAGE;
use alkanet_routes_core::Mode;
use alkanet_routes_tor::{Own, Tor, USUAL_PORT, pinned};
use std::env;
use std::path::Path;

/// For a Tor program that listens elsewhere, such as the one in Tor Browser with 9150.
const PORT: &str = "ALKANET_TOR_PORT";

/// The Tor program that someone names, or our own, or one that already runs.
/// Without a folder for data, nothing may be saved, so our own Tor is not used.
pub fn tor(data: Option<&Path>) -> Tor {
    let named = env::var(PORT).ok().and_then(|port| port.parse().ok());
    if let Some(port) = named {
        return Tor::new(port);
    }
    data.and_then(own).unwrap_or_else(|| Tor::new(USUAL_PORT))
}

/// The plugin next to this app. People can remove it.
fn own(data: &Path) -> Option<Tor> {
    let app = env::current_exe().ok()?;
    let folder = app.parent()?.join("plugins").join("tor");
    let is_genuine = |folder: &Path| holds_exactly(folder, &pinned(), sha256);
    folder.is_dir().then(|| {
        Tor::own(Own {
            folder,
            data: data.join("tor"),
            is_genuine: Box::new(is_genuine),
            more: Vec::new(),
        })
    })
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
