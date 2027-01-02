// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A pretended Tor, with one relay behind it.

use crate::relay::Relay;
use alkanet_relays_core::MAX_MESSAGE;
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
pub fn serve_tor(listener: TcpListener, relay: Relay, paths: Paths) {
    thread::spawn(move || {
        for connection in listener.incoming().map_while(Result::ok) {
            let (relay, paths) = (relay.clone(), Arc::clone(&paths));
            thread::spawn(move || forward(connection, &relay, &paths));
        }
    });
}

fn forward(mut connection: TcpStream, relay: &Relay, paths: &Paths) -> Option<()> {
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
    answer(connection, relay, path, paths)
}

/// Lets the relay answer one request, and notes the mailbox that the path was used for.
/// # Panics
/// If the request is not one of ours.
pub fn answer(
    mut connection: TcpStream,
    relay: &Relay,
    path: Vec<u8>,
    paths: &Paths,
) -> Option<()> {
    let request = read(&mut connection, MAX_MESSAGE).ok()?;
    let mut read = Vec::new();
    let answer = relay.answer_and_show(&request, 1, |bytes| read.push(bytes.to_vec()))?;
    let used = (path, mailbox(&read[0]));
    paths.lock().expect("nobody panics").insert(used);
    write(&mut connection, &answer).ok()
}

fn mailbox(request: &[u8]) -> Vec<u8> {
    use alkanet_relays_core::Request;
    match Request::decode(request).expect("requests are valid") {
        Request::Open { address, .. }
        | Request::Next { address, .. }
        | Request::Show { address, .. }
        | Request::Look { address } => address.0.to_vec(),
        // Each call has a lane of its own.
        Request::Meet { token } => token.0.to_vec(),
        Request::Drop { envelope } => {
            let envelope = alkanet_envelope_core::Envelope::decode(&envelope);
            envelope.expect("envelopes are valid").to.0.to_vec()
        }
    }
}
