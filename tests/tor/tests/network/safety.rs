// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What Tor itself does, which we rely on.

use alkanet_routes_tor::Tor;
use std::io::{Read, Write};
use std::net::TcpStream;
use tor_tests::network::Network;
use tor_tests::service::circuit;
use tor_tests::suite::retry;
use tor_tests::{PATIENCE, connections};

pub fn tor_keeps_lanes_apart(network: &Network) {
    let service = network.service();
    let tor = Tor::new(network.port);
    let connect = |lane: &[u8]| {
        let connection = retry("Tor finds the service", PATIENCE, || {
            tor.connect(&service.address, lane).ok()
        });
        let mut arrived = service.listener.accept().expect("it arrives").0;
        (
            circuit(&mut arrived).expect("Tor names it"),
            connection,
            arrived,
        )
    };
    let (first, again, other) = (connect(b"one"), connect(b"one"), connect(b"two"));
    // Without this, the next line would prove nothing.
    assert_eq!(first.0, again.0, "the same lane shares a circuit");
    assert_ne!(first.0, other.0, "another lane has its own");
}

/// Our own code never asks for these. This is a second lock on the same door.
pub fn tor_refuses_everything_but_onion_services(network: &Network) {
    let service = network.service();
    let port = service.listener.local_addr().expect("it listens").port();
    for host in ["127.0.0.1", "localhost", "relay.example"] {
        let mut tor = TcpStream::connect(("127.0.0.1", network.port)).expect("Tor runs");
        tor.set_read_timeout(Some(PATIENCE)).expect("it can");
        tor.write_all(&[5, 1, 0]).expect("Tor listens");
        let mut answer = [0; 2];
        tor.read_exact(&mut answer).expect("Tor answers");
        assert_eq!(answer, [5, 0]);
        let length = u8::try_from(host.len()).expect("it is short");
        let request = [&[5, 1, 0, 3, length], host.as_bytes(), &port.to_be_bytes()].concat();
        tor.write_all(&request).expect("Tor listens");
        tor.read_exact(&mut answer).expect("Tor answers");
        assert_eq!(answer, [5, 2], "{host} is not allowed");
    }
}

pub fn nothing_left_this_computer(network: &Network) {
    let relays = network.relays();
    assert_eq!(relays.len(), Network::size(), "{relays:?}");
    let local = relays.iter().all(|relay| relay.contains(" 127.0.0.1 "));
    assert!(local, "{relays:?}");

    let mut processes = network.processes();
    for process in &processes {
        assert!(!connections::of(&[*process]).is_empty(), "each one listens");
    }
    // The devices of the tests are in this process.
    processes.push(std::process::id());
    let found = connections::of(&processes);
    let elsewhere = |ip: std::net::IpAddr| !ip.is_loopback() && !ip.is_unspecified();
    let elsewhere: Vec<_> = found.iter().filter(|one| elsewhere(one.ip())).collect();
    assert!(elsewhere.is_empty(), "{elsewhere:?}");
}
