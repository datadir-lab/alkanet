// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A call goes only through Tor, and waits rather than taking another route (ADR-0069).

use alkanet_routes_core::{call_address, with_key};
use alkanet_routes_tor::Tor;
use e2e_tests::tor::onion;
use std::io::ErrorKind;
use std::net::TcpListener;

#[test]
fn a_call_waits_instead_of_using_a_weaker_route() {
    let trap = TcpListener::bind("127.0.0.1:0").unwrap();
    trap.set_nonblocking(true).unwrap();
    let relay = with_key(
        &format!("{},{}", trap.local_addr().unwrap(), onion()),
        [7; 32],
    );
    // The port is free again at once, so Tor is not running.
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let tor = Tor::new(port.port());
    let service = call_address(&relay).expect("the relay has an onion address");
    assert!(service.contains(".onion"));
    assert!(tor.join_call(service, &[9; 32], b"join").is_err());
    assert!(
        !tor.is_running(),
        "the screen can say that Tor is not reachable"
    );
    let reached = trap.accept().map(|_| ()).map_err(|error| error.kind());
    assert_eq!(
        reached,
        Err(ErrorKind::WouldBlock),
        "nothing connected directly"
    );
}
