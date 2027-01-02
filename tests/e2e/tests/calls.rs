// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Two sides of a call meet at the real relay, and frames cross (ADR-0069).

use alkanet_crypto_core::{RelayKey, RequestSealer};
use alkanet_crypto_signal::{Requests, SystemRandom};
use alkanet_relays_core::{CALL_FRAME, MAX_MESSAGE, Refusal, Request, Response, Token};
use alkanet_routes_core::key;
use alkanet_routes_direct::{read, write};
use e2e_tests::process::Program;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::thread;
use std::time::Duration;

/// Joins a call at the relay, and returns the connection and the relay's answer.
fn join(relay: &str, token: Token) -> (TcpStream, Response) {
    let (host, _) = relay.split_once('#').expect("the address has a key");
    let relay_key = RelayKey(key(relay).expect("the key is valid"));
    let request = Request::Meet { token }.encode();
    let (sealed, answer_key) = Requests
        .seal_request(relay_key, &request, &mut SystemRandom)
        .expect("it seals");
    let mut connection = TcpStream::connect(host).expect("the relay listens");
    connection
        .set_read_timeout(Some(Duration::from_secs(70)))
        .expect("a timeout can be set");
    write(&mut connection, &sealed).expect("it is sent");
    let answer = read(&mut connection, MAX_MESSAGE).expect("the relay answers");
    let answer = Requests
        .open_answer(&answer_key, &answer)
        .expect("it opens");
    (
        connection,
        Response::decode(&answer).expect("it is a response"),
    )
}

/// A frame whose bytes say who sent it and its number.
fn frame(side: u8, number: u8) -> [u8; CALL_FRAME] {
    let mut frame = [side; CALL_FRAME];
    frame[0] = number;
    frame
}

#[test]
fn two_sides_meet_at_the_relay_and_frames_cross_both_ways() {
    let mut relay = Program::start("alkanet-relay", &["127.0.0.1:0"]);
    let address = relay.wait_for("people enter: ");
    let token = Token([9; 32]);
    // Either side may come first: the other one finds it waiting.
    let first = {
        let address = address.clone();
        thread::spawn(move || join(&address, token))
    };
    let (mut second, met) = join(&address, token);
    assert_eq!(met, Response::Met);
    let (mut first, met) = first.join().expect("the first side does not panic");
    assert_eq!(met, Response::Met);
    for number in 0..50 {
        first.write_all(&frame(1, number)).expect("it is sent");
        second.write_all(&frame(2, number)).expect("it is sent");
        let mut got = [0; CALL_FRAME];
        second.read_exact(&mut got).expect("a frame arrives");
        assert_eq!(got, frame(1, number));
        first.read_exact(&mut got).expect("a frame arrives");
        assert_eq!(got, frame(2, number));
    }
    drop(first);
    let mut rest = Vec::new();
    let _ = second.read_to_end(&mut rest);
    assert!(rest.is_empty(), "the call ends for both");
    let (_, again) = join(&address, token);
    assert_eq!(
        again,
        Response::Refused(Refusal::NoAccess),
        "a token works once"
    );
}
