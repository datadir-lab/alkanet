// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A relay for apps without a window.

use alkanet_crypto_signal::{RelayIdentity, SystemRandom};
use alkanet_relays_core::{Limits, MAX_MESSAGE, Mailboxes};
use alkanet_routes_core::with_key;
use alkanet_routes_direct::{read, write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

/// A client that sends nothing, or reads nothing, blocks the others only this long.
const SLOW_CLIENT: Duration = Duration::from_secs(5);
/// Requests that the relays of this test program could not answer.
static REFUSED: AtomicUsize = AtomicUsize::new(0);

/// How many requests the relays refused, for the message of a wait that ran out.
pub fn refused() -> usize {
    REFUSED.load(Ordering::Relaxed)
}

/// A relay that answers one connection after the other. It never stops for a bad or silent client (ADR-0060).
pub fn start_relay() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port is free");
    let address = listener
        .local_addr()
        .expect("it has an address")
        .to_string();
    let identity = RelayIdentity::create(&mut SystemRandom);
    let address = with_key(&address, identity.public().0);
    thread::spawn(move || {
        let mut mailboxes = Mailboxes::new(Limits::default());
        for mut connection in listener.incoming().map_while(Result::ok) {
            let request =
                patient(&connection).and_then(|()| read(&mut connection, MAX_MESSAGE).ok());
            let Some(request) = request else { continue };
            let respond = |request: &[u8]| mailboxes.answer(request, 1);
            if let Ok(answer) = identity.answer(&request, &mut SystemRandom, respond) {
                let _ = write(&mut connection, &answer);
            } else {
                REFUSED.fetch_add(1, Ordering::Relaxed);
                eprintln!("the test relay refused a request");
            }
        }
    });
    address
}

fn patient(connection: &TcpStream) -> Option<()> {
    connection.set_read_timeout(Some(SLOW_CLIENT)).ok()?;
    connection.set_write_timeout(Some(SLOW_CLIENT)).ok()
}

/// The address of a relay that does not exist.
pub fn nowhere() -> String {
    with_key("127.0.0.1:1", [7; 32])
}

#[test]
fn a_silent_client_does_not_block_the_relay() {
    use crate::app::{App, become_contacts};
    let relay = start_relay();
    let address = relay
        .split_once('#')
        .map_or(relay.as_str(), |(address, _)| address);
    let _silent = std::net::TcpStream::connect(address).expect("the relay listens");
    let (mut ana, mut ben) = (App::start("Ana", &relay), App::start("Ben", &relay));
    become_contacts((&mut ana, "Ana"), (&mut ben, "Ben"));
}
