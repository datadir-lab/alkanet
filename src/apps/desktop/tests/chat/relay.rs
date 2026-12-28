// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A relay for apps without a window.

use alkanet_crypto_signal::{RelayIdentity, SystemRandom};
use alkanet_relays_core::{Limits, MAX_MESSAGE, Mailboxes};
use alkanet_routes_core::with_key;
use alkanet_routes_direct::{read, write};
use std::net::TcpListener;
use std::thread;

/// A relay that answers one connection after the other.
pub fn start_relay() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port is free");
    let address = listener
        .local_addr()
        .expect("it has an address")
        .to_string();
    let identity = RelayIdentity::create(&mut SystemRandom);
    let address = with_key(&address, identity.public().0);
    thread::spawn(move || {
        let mut mailboxes = Mailboxes::new(Limits::default());
        for mut connection in listener.incoming().map_while(Result::ok) {
            if let Ok(request) = read(&mut connection, MAX_MESSAGE) {
                let respond = |request: &[u8]| mailboxes.answer(request, 1);
                let answer = identity.answer(&request, &mut SystemRandom, respond);
                let _ = write(&mut connection, &answer.expect("apps ask correctly"));
            }
        }
    });
    address
}

/// The address of a relay that does not exist.
pub fn nowhere() -> String {
    with_key("127.0.0.1:1", [7; 32])
}
