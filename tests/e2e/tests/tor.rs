// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Two real devices in private mode, with a pretended Tor and a relay behind it. See ADR-0026.

use alkanet_crypto_signal::{SignalSessions, SystemRandom};
use alkanet_messaging_core::{Client, Profile, Request, State};
use alkanet_messaging_driver::{Device, Nowhere, Surroundings, now};
use alkanet_relays_core::MAX_MESSAGE;
use alkanet_routes_core::Mode;
use alkanet_routes_direct::{ask, exchange};
use alkanet_routes_tor::Tor;
use e2e_tests::relay::Relay;
use e2e_tests::tor::{Path, Paths, onion, serve_tor};
use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

struct Person {
    device: Device<SignalSessions>,
    news: Receiver<()>,
}

fn person(name: &str, relay: &str, tor: &Arc<Tor>) -> Person {
    let profile = Profile {
        name: name.to_owned(),
        relay: relay.to_owned(),
    };
    let sessions = SignalSessions::new(&mut SystemRandom);
    let client = Client::new(sessions, profile, Mode::Private, now(&mut SystemRandom));
    let (sender, news) = channel();
    let tor = Arc::clone(tor);
    let connection = move |request: &Request| match request.mode {
        Mode::Fast => ask(&request.relay, &request.bytes, MAX_MESSAGE).ok(),
        Mode::Private => {
            let mut connection = tor.connect(&request.relay, &request.lane.0).ok()?;
            exchange(&mut connection, &request.bytes, MAX_MESSAGE).ok()
        }
    };
    let surroundings = Surroundings {
        random: Box::new(SystemRandom),
        store: Box::new(Nowhere),
        routes: vec![Mode::Fast, Mode::Private],
        connection: Box::new(connection),
        changed: Box::new(move || {
            let _ = sender.send(());
        }),
    };
    let device = Device::start(client, surroundings);
    Person { device, news }
}

impl Person {
    fn wait(&self, what: &str, reached: impl Fn(&Client<SignalSessions>) -> bool) {
        let start = Instant::now();
        while !self.device.act(|client, _| reached(client)) {
            assert!(start.elapsed() < Duration::from_secs(60), "{what}");
            let _ = self.news.recv_timeout(Duration::from_secs(1));
        }
    }
}

fn states(client: &Client<SignalSessions>) -> Vec<State> {
    let contacts = client.contacts().values();
    let messages = contacts.flat_map(|contact| contact.messages.iter());
    messages.map(|message| message.state).collect()
}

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
    let (ana, ben) = (person("Ana", &relay, &tor), person("Ben", &relay, &tor));
    let invite = ana.device.act(Client::invite).unwrap();
    let ana_id = ben
        .device
        .act(|client, moment| client.accept(&invite, "Ana", moment))
        .unwrap();
    ben.device
        .act(|client, moment| client.write(ana_id, "only over Tor", moment))
        .unwrap();
    let tried = ben.news.recv_timeout(Duration::from_secs(60));
    tried.expect("Ben tries to reach the relay");
    assert!(!tor.is_running());
    assert_eq!(ben.device.act(|client, _| states(client)), [State::Waiting]);

    let paths = Paths::default();
    let listener = TcpListener::bind(port).unwrap();
    serve_tor(listener, server, Arc::clone(&paths));
    ana.wait("Ana has it", |client| states(client) == [State::Received]);
    ben.wait("Ben knows", |client| states(client) == [State::Delivered]);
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
