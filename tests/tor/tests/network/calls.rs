// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0069 with the real Tor: both sides of a call reach the relay at its onion address, each on its own
//! lane, and frames of one size cross it at the pace the relay allows. It also prints how long a frame takes from one
//! side to the other.

use alkanet_crypto_core::{RelayKey, RequestSealer};
use alkanet_crypto_signal::{Requests, SystemRandom};
use alkanet_relays_core::{Request, Response, Token};
use alkanet_routes_core::key;
use alkanet_routes_tor::Tor;
use e2e_tests::process::Program;
use std::io::{Read, Write, copy};
use std::net::{Shutdown, TcpStream};
use std::thread;
use std::time::{Duration, Instant};
use tor_tests::PATIENCE;
use tor_tests::network::Network;
use tor_tests::service::{Service, circuit};

/// The size of a frame on the wire, as the relay requires it.
const FRAME: usize = 188;
/// Ten seconds of a call.
const FRAMES: usize = 500;
const PACE: Duration = Duration::from_millis(20);

pub fn a_call_crosses_tor_and_reports_its_delay(network: &Network) {
    let mut relay = Program::start("alkanet-relay", &["127.0.0.1:0"]);
    let direct = relay.wait_for("people enter: ");
    let (host, relay_key) = direct.split_once('#').expect("the address has a key");
    let service = network.service();
    let onion = format!("{}#{relay_key}", service.address);
    forward(service, host.to_owned());
    let client = network.client("calls");
    let mut program = network.run(&client.settings);
    program.wait_until(PATIENCE, |line| line.contains("Bootstrapped 100%"));
    let tor = Tor::new(client.port);
    let token = Token([9; 32]);
    let ben = thread::scope(|scope| {
        let ben = scope.spawn(|| join(&tor, &onion, token, b"ben"));
        let ana = join(&tor, &onion, token, b"ana");
        let ben = ben.join().expect("Ben does not panic");
        let (ana, ben) = match (ana, ben) {
            (Ok(ana), Ok(ben)) => (ana, ben),
            (Err(error), _) | (_, Err(error)) => {
                panic!(
                    "{error}. The Tor program of this test said:\n  {}",
                    program.said()
                )
            }
        };
        // Both sides send all the time, also in silence, as the app does: the relay ends a call whose side is
        // quiet for longer than it waits for a read.
        let ben_speaks = ben.try_clone().expect("it can be shared");
        let ana_hears = ana.try_clone().expect("it can be shared");
        let back = scope.spawn(move || talk(ben_speaks, ana_hears));
        let mut delays = talk(ana, ben.try_clone().expect("it can be shared"));
        delays.extend(back.join().expect("Ben's side does not panic"));
        report(delays);
        ben
    });
    let _ = ben.shutdown(Shutdown::Both);
}

/// The onion service leads to the relay on this computer.
fn forward(service: Service, relay: String) {
    thread::spawn(move || {
        for mut incoming in service.listener.incoming().map_while(Result::ok) {
            let relay = relay.clone();
            thread::spawn(move || {
                circuit(&mut incoming)?;
                let outgoing = TcpStream::connect(&relay).ok()?;
                let (mut back, mut onward) =
                    (incoming.try_clone().ok()?, outgoing.try_clone().ok()?);
                thread::spawn(move || copy(&mut onward, &mut back));
                let mut outgoing = outgoing;
                copy(&mut incoming, &mut outgoing).ok()
            });
        }
    });
}

/// Joins the call through Tor, or says why not within the patience of the network.
fn join(tor: &Tor, relay: &str, token: Token, lane: &[u8]) -> Result<TcpStream, String> {
    let service = alkanet_routes_core::call_address(relay).expect("the relay has an onion address");
    let relay_key = RelayKey(key(relay).expect("the key is valid"));
    let request = Request::Meet { token }.encode();
    let (sealed, answer_key) = Requests
        .seal_request(relay_key, &request, &mut SystemRandom)
        .expect("it seals");
    // A new client of Tor takes a moment until it can reach an onion service.
    let began = Instant::now();
    let mut tries = 0;
    let (connection, answer) = loop {
        tries += 1;
        match tor.join_call(service, lane, &sealed) {
            Ok(joined) => break joined,
            Err(error) if began.elapsed() >= PATIENCE => {
                let took = began.elapsed().as_secs();
                return Err(format!(
                    "Tor did not join the call in {tries} tries and {took} s: {error}"
                ));
            }
            Err(_) => {}
        }
        thread::park_timeout(Duration::from_secs(1));
    };
    let answer = Requests
        .open_answer(&answer_key, &answer)
        .expect("it opens");
    assert_eq!(Response::decode(&answer), Ok(Response::Met));
    Ok(connection)
}

/// Sends a frame every 20 ms, and notes when each one arrives. Returns the delay of each.
fn talk(mut speaking: TcpStream, mut listening: TcpStream) -> Vec<Duration> {
    let began = Instant::now();
    let heard = thread::spawn(move || {
        let mut arrived = Vec::with_capacity(FRAMES);
        let mut frame = [0; FRAME];
        for _ in 0..FRAMES {
            listening
                .read_exact(&mut frame)
                .expect("every frame arrives");
            let number = u64::from_be_bytes(frame[..8].try_into().expect("8 bytes"));
            arrived.push((number, began.elapsed()));
        }
        arrived
    });
    // Never faster than the relay allows: a late frame moves the next ones, instead of a burst.
    let mut sent = Vec::with_capacity(FRAMES);
    for number in 0..FRAMES {
        let due = sent.last().map_or(Duration::ZERO, |last| *last + PACE);
        while began.elapsed() < due {
            thread::park_timeout(due.saturating_sub(began.elapsed()));
        }
        let mut frame = [0; FRAME];
        frame[..8].copy_from_slice(&(number as u64).to_be_bytes());
        sent.push(began.elapsed());
        speaking.write_all(&frame).expect("the relay takes it");
    }
    let arrived = heard.join().expect("the listener does not panic");
    let sent_at = |number: u64| sent[usize::try_from(number).expect("few frames")];
    arrived
        .into_iter()
        .map(|(number, at)| at.saturating_sub(sent_at(number)))
        .collect()
}

fn report(mut delays: Vec<Duration>) {
    delays.sort();
    let at = |part: usize| delays[(delays.len() - 1) * part / 100].as_millis();
    println!(
        "Tor, test network on this computer, {} frames of {FRAME} bytes every 20 ms: delay median {} ms, p95 {} ms, \
         longest {} ms",
        delays.len(),
        at(50),
        at(95),
        at(100)
    );
}
