// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A pretended Tor, with one relay behind it.

use alkanet_relays_core::{Limits, MAX_MESSAGE, Mailboxes};
use alkanet_routes_direct::{read, write};
use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;

/// A path that Tor keeps apart from others, and the mailbox that was used on it.
pub type Path = (Vec<u8>, Vec<u8>);
pub type Paths = Arc<Mutex<BTreeSet<Path>>>;

/// The address of the only relay behind the pretended Tor.
#[must_use]
pub fn onion() -> String {
    format!("{}.onion:4600", "relay".repeat(12).split_at(56).0)
}

/// Forwards everything to a relay in memory, and notes which mailbox each path is used for.
/// # Panics
/// Not itself, only the threads that it starts.
pub fn serve_tor(listener: TcpListener, paths: Paths) {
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
    paths.lock().expect("nobody panics").insert((path, mailbox));
    let answer = relay.lock().expect("nobody panics").answer(&request, 1);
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
