// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Speaks with a pretended Tor. Every byte that Tor would see is checked. See ADR-0026.

use alkanet_routes_tor::Tor;
use std::io::{ErrorKind, Read, Write};
use std::net::TcpListener;
use std::thread::{self, JoinHandle};

const SERVICE: &str = "aaaabbbbccccddddeeeeffffgggghhhhiiiijjjjkkkkllllmmmmnnnn.onion:4600";
const GREETING: &[u8] = &[5, 2, 1, 0];

/// Sends `answers` in one piece, and returns what it was told until the other side closes.
fn pretend(answers: &[&[u8]]) -> (Tor, JoinHandle<Vec<u8>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port is free");
    let port = listener.local_addr().expect("it has one").port();
    let answers = answers.concat();
    let server = thread::spawn(move || {
        let (mut connection, _) = listener.accept().expect("someone connects");
        let _ = connection.write_all(&answers);
        let _ = connection.shutdown(std::net::Shutdown::Write);
        let mut heard = Vec::new();
        let _ = connection.read_to_end(&mut heard);
        heard
    });
    (Tor::new(port), server)
}

#[test]
fn tor_gets_the_name_and_a_lane_of_its_own() {
    let connected = &[5, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    let (tor, server) = pretend(&[GREETING, connected, b"from the relay"]);
    let mut connection = tor.connect(SERVICE, &[0xAB, 0x01]).unwrap();
    let mut answer = String::new();
    connection.read_to_string(&mut answer).unwrap();
    assert_eq!(answer, "from the relay", "nothing is lost or left over");
    connection.write_all(b"request").unwrap();
    drop(connection);
    let mut wanted = vec![5, 1, 2, 1, 7];
    wanted.extend(b"alkanet\x04ab01");
    wanted.extend([5, 1, 0, 3, 62]);
    wanted.extend(&SERVICE.as_bytes()[..62]);
    wanted.extend(4600_u16.to_be_bytes());
    wanted.extend(b"request");
    assert_eq!(server.join().unwrap(), wanted);
    assert!(tor.is_running());
}

#[test]
fn every_form_of_answer_is_understood() {
    for connected in [
        &[
            5, 0, 0, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ][..],
        &[5, 0, 0, 3, 2, b'h', b'i', 0, 0],
    ] {
        let (tor, _) = pretend(&[GREETING, connected, b"!"]);
        let mut answer = String::new();
        let mut connection = tor.connect(SERVICE, b"").unwrap();
        connection.read_to_string(&mut answer).unwrap();
        assert_eq!(answer, "!");
    }
}

#[test]
fn an_unreachable_service_is_not_a_missing_tor() {
    let (tor, _) = pretend(&[GREETING, &[5, 4, 0, 1, 0, 0, 0, 0, 0, 0]]);
    let error = tor.connect(SERVICE, b"").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::HostUnreachable);
    assert!(tor.is_running());
}

/// Another program may use the port, or Tor may be set up not to keep lanes apart.
#[test]
fn whatever_is_not_tor_is_refused_before_it_learns_the_relay() {
    let answers: [&[&[u8]]; 6] = [
        &[&[5, 0]],
        // It would connect, but without lanes.
        &[&[5, 0, 1, 0], &[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]],
        &[&[5, 0xFF]],
        &[&[5, 2, 1, 1]],
        &[b"HTTP/1.1 400 Bad Request\r\n\r\n"],
        &[],
    ];
    for answers in answers {
        let (tor, server) = pretend(answers);
        assert!(tor.connect(SERVICE, b"lane").is_err());
        assert!(!tor.is_running());
        let heard = server.join().unwrap();
        assert!(!heard.windows(5).any(|part| part == b"onion"));
    }
}

#[test]
fn damaged_answers_are_refused() {
    let answers: [&[&[u8]]; 4] = [
        &[GREETING, &[4, 0, 0, 1, 0, 0, 0, 0, 0, 0]],
        &[GREETING, &[5, 0, 0, 9, 0, 0, 0, 0, 0, 0]],
        &[GREETING, &[5, 0, 0, 1, 0, 0]],
        &[GREETING],
    ];
    for answers in answers {
        assert!(pretend(answers).0.connect(SERVICE, b"").is_err());
    }
}

/// The last computer in the Tor network could read our requests.
#[test]
fn only_onion_services_are_reached() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let tor = Tor::new(listener.local_addr().unwrap().port());
    for relay in [
        "relay.example:4600",
        "127.0.0.1:4600",
        "x.onion",
        "x.onion:port",
        "",
    ] {
        let error = tor.connect(relay, b"").unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidInput, "{relay}");
    }
    let nobody = listener.accept().unwrap_err();
    assert_eq!(nobody.kind(), ErrorKind::WouldBlock, "Tor was not asked");
}

#[test]
fn a_missing_tor_is_noticed() {
    let free = TcpListener::bind("127.0.0.1:0").unwrap();
    let tor = Tor::new(free.local_addr().unwrap().port());
    drop(free);
    assert!(tor.connect(SERVICE, b"").is_err());
    assert!(!tor.is_running());
}
