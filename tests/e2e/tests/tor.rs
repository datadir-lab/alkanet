// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Two real devices in private mode, with a pretended Tor and a relay behind it. See ADR-0026.

use alkanet_crypto_signal::{SignalSessions, SystemRandom};
use alkanet_messaging_core::{Client, Profile, Request, State};
use alkanet_messaging_driver::{Device, Nowhere, Surroundings, now};
use alkanet_relays_core::{Limits, MAX_MESSAGE, Mailboxes};
use alkanet_routes_core::Mode;
use alkanet_routes_direct::{ask, exchange, read, write};
use alkanet_routes_tor::Tor;
use std::collections::BTreeSet;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// A path that Tor keeps apart from others, and the mailbox that was used on it.
type Path = (Vec<u8>, Vec<u8>);
type Paths = Arc<Mutex<BTreeSet<Path>>>;

fn onion() -> String {
    format!("{}.onion:4600", "relay".repeat(12).split_at(56).0)
}

/// Forwards everything to a relay in memory, and notes which mailbox each path is used for.
fn serve_tor(listener: TcpListener, paths: Paths) {
    let relay = Arc::new(Mutex::new(Mailboxes::new(Limits::default())));
    thread::spawn(move || {
        for connection in listener.incoming().map_while(Result::ok) {
            let (relay, paths) = (Arc::clone(&relay), Arc::clone(&paths));
            thread::spawn(move || forward(connection, &relay, &paths));
        }
    });
}

fn forward(mut connection: TcpStream, relay: &Mutex<Mailboxes>, paths: &Paths) -> Option<()> {
    let take = |connection: &mut TcpStream, length: usize| {
        let mut bytes = vec![0; length];
        connection.read_exact(&mut bytes).ok().map(|()| bytes)
    };
    take(&mut connection, 3)?;
    connection.write_all(&[5, 2]).ok()?;
    let name = take(&mut connection, 2)?[1];
    take(&mut connection, name.into())?;
    let password = take(&mut connection, 1)?[0];
    let path = take(&mut connection, password.into())?;
    connection.write_all(&[1, 0]).ok()?;
    let host = take(&mut connection, 5)?[4];
    let host = take(&mut connection, host.into())?;
    take(&mut connection, 2)?;
    assert!(onion().as_bytes().starts_with(&host), "only our relay");
    connection.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).ok()?;
    let request = read(&mut connection, MAX_MESSAGE).ok()?;
    let mailbox = mailbox(&request);
    paths.lock().unwrap().insert((path, mailbox));
    let answer = relay.lock().unwrap().answer(&request, 1);
    write(&mut connection, &answer).ok()
}

fn mailbox(request: &[u8]) -> Vec<u8> {
    use alkanet_relays_core::Request;
    match Request::decode(request).expect("requests are valid") {
        Request::Open { address, .. } | Request::Next { address, .. } => address.0.to_vec(),
        Request::Drop { envelope } => {
            let envelope = alkanet_envelope_core::Envelope::decode(&envelope);
            envelope.expect("envelopes are valid").to.0.to_vec()
        }
    }
}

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
    let relay = format!("{},{}", trap.local_addr().unwrap(), onion());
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
    serve_tor(TcpListener::bind(port).unwrap(), Arc::clone(&paths));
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
