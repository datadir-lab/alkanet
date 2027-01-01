// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A whole call through the real relay, with the real keys: speech goes one way, silence the other, and every
//! frame on the way has one size (ADR-0062).

use alkanet_calls_line::{Connection, Line, Microphone, Speaker};
use alkanet_crypto_calls::call_keys;
use alkanet_crypto_core::{RelayKey, RequestSealer, Side};
use alkanet_crypto_signal::{Requests, SystemRandom};
use alkanet_relays_core::{MAX_MESSAGE, Request, Response, Token};
use alkanet_routes_core::key;
use alkanet_routes_direct::{read, write};
use alkanet_voice_core::BLOCK_SAMPLES;
use e2e_tests::process::Program;
use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::Duration;

/// A connection to the relay. The app gets it from `Tor::join_call`; here it is direct, on this computer.
struct Joined(TcpStream);

impl Read for Joined {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.0.read(buffer)
    }
}

impl Write for Joined {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.0.write(buffer)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl Connection for Joined {
    fn share(&self) -> io::Result<Self> {
        self.0.try_clone().map(Self)
    }

    fn close(&self) {
        let _ = self.0.shutdown(Shutdown::Both);
    }
}

fn join(relay: &str, token: Token) -> Joined {
    let (host, _) = relay.split_once('#').expect("the address has a key");
    let relay_key = RelayKey(key(relay).expect("the key is valid"));
    let request = Request::Meet { token }.encode();
    let (sealed, answer_key) = Requests
        .seal_request(relay_key, &request, &mut SystemRandom)
        .expect("it seals");
    let mut connection = TcpStream::connect(host).expect("the relay listens");
    write(&mut connection, &sealed).expect("it is sent");
    let answer = read(&mut connection, MAX_MESSAGE).expect("the relay answers");
    let answer = Requests
        .open_answer(&answer_key, &answer)
        .expect("it opens");
    assert_eq!(Response::decode(&answer), Ok(Response::Met));
    Joined(connection)
}

struct Voice(bool);

impl Microphone for Voice {
    fn take(&mut self, samples: &mut [i16; BLOCK_SAMPLES]) -> usize {
        if !self.0 {
            return 0;
        }
        for (at, sample) in samples.iter_mut().enumerate() {
            let place = i16::try_from(at % 40).expect("small");
            *sample = (20 - (place - 20).abs()) * 100;
        }
        BLOCK_SAMPLES
    }
}

/// Passes on how loud each 20 ms were.
struct Ear(Sender<i16>);

impl Speaker for Ear {
    fn play(&mut self, samples: &[i16; BLOCK_SAMPLES]) {
        let loudest = samples.iter().map(|sample| sample.abs()).max();
        let _ = self.0.send(loudest.unwrap_or(0));
    }
}

#[test]
fn a_call_through_the_relay_carries_speech_with_the_real_keys() {
    let mut relay = Program::start("alkanet-relay", &["127.0.0.1:0"]);
    let address = relay.wait_for("people enter: ");
    let (offer, answer, token) = ([1; 32], [2; 32], Token([3; 32]));
    let ana = {
        let address = address.clone();
        thread::spawn(move || join(&address, token))
    };
    let ben = join(&address, token);
    let ana = ana.join().expect("Ana does not panic");
    let (to_ana, ana_hears) = channel();
    let (to_ben, ben_hears) = channel();
    let keys = |side| call_keys(&offer, &answer, side).expect("keys are made");
    let speaking = Line::start(ana, keys(Side::Caller), Voice(true), Ear(to_ana));
    let listening = Line::start(ben, keys(Side::Callee), Voice(false), Ear(to_ben));
    let (speaking, listening) = (speaking.expect("it starts"), listening.expect("it starts"));
    let wait = Duration::from_secs(10);
    let heard: Vec<i16> = (0..50)
        .map(|_| ben_hears.recv_timeout(wait).expect("sound arrives"))
        .collect();
    assert!(
        heard.iter().skip(1).all(|loudest| *loudest > 1_000),
        "{heard:?}"
    );
    let back: Vec<i16> = (0..50)
        .map(|_| ana_hears.recv_timeout(wait).expect("silence arrives"))
        .collect();
    assert!(back.iter().all(|loudest| *loudest < 100), "{back:?}");
    drop(speaking);
    while ben_hears.recv_timeout(wait).is_ok() {}
    assert!(!listening.is_running(), "the call ends for both");
}
