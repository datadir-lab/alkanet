// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Two real devices in private mode, with a pretended Tor and a relay behind it. See ADR-0026.

use alkanet_messaging_core::State;
use alkanet_routes_tor::Tor;
use e2e_tests::online::{Person, own_states, states};
use e2e_tests::relay::Relay;
use e2e_tests::tor::{Path, Paths, onion, serve_tor};
use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::net::TcpListener;
use std::sync::Arc;

/// The relay has a direct address as well, where a trap notices every attempt.
#[test]
fn nothing_connects_directly_and_messages_wait_for_tor() {
    let trap = TcpListener::bind("127.0.0.1:0").unwrap();
    trap.set_nonblocking(true).unwrap();
    let server = Relay::default();
    let relay = server.address(&format!("{},{}", trap.local_addr().unwrap(), onion()));
    // The port is free again at once, so Tor is not running yet.
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let tor = Arc::new(Tor::new(port.port()));
    let (ana, ben) = (
        Person::start("Ana", &relay, &tor),
        Person::start("Ben", &relay, &tor),
    );
    let _ = ben.meet(&ana, "only over Tor");
    ben.wait("Ben tries", |_| !tor.is_running());
    assert_eq!(ben.device.act(|client, _| states(client)), [State::Waiting]);

    let paths = Paths::default();
    let listener = TcpListener::bind(port).unwrap();
    serve_tor(listener, server, Arc::clone(&paths));
    ana.allow();
    ana.wait("Ana has it", |client| states(client) == [State::Received]);
    ana.reply("thanks");
    ben.wait("Ben knows", |client| {
        own_states(client) == [State::Delivered]
    });
    assert!(tor.is_running());
    let nobody = trap.accept().unwrap_err();
    assert_eq!(nobody.kind(), ErrorKind::WouldBlock, "nobody came directly");

    let paths = paths.lock().unwrap();
    let count = |part: fn(&Path) -> &Vec<u8>| paths.iter().map(part).collect::<BTreeSet<_>>().len();
    assert_eq!(paths.len(), 2, "one mailbox for each direction");
    assert_eq!(
        (count(|(path, _)| path), count(|(_, mailbox)| mailbox)),
        (2, 2)
    );
}
