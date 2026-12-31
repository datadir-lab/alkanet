// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A relay. It keeps messages in memory, joins the two sides of calls, and logs nothing about its users.

mod calls;

use crate::calls::{Calls, now};
use alkanet_crypto_signal::{RelayIdentity, SystemRandom};
use alkanet_relays_core::{Limits, MAX_MESSAGE, Mailboxes, Request};
use alkanet_routes_core::{read_key, with_key, write_key};
use alkanet_routes_direct::{PATIENCE, read, write};
use std::env;
use std::io;
use std::net::{TcpListener, TcpStream};
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

const USAGE: &str = "\
usage: alkanet-relay [host:port]    (default 127.0.0.1:4600)
       alkanet-relay new-key        prints a new secret key for ALKANET_RELAY_KEY";
/// Has the secret key. It is no argument, because other people on the computer can see those.
const KEY: &str = "ALKANET_RELAY_KEY";
/// Further connections are closed at once, so that a flood cannot use up all memory.
const MAX_CONNECTIONS: usize = 512;

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let address = match arguments.as_slice() {
        [] => "127.0.0.1:4600",
        [command] if command == "new-key" => {
            println!(
                "{}",
                write_key(*RelayIdentity::create(&mut SystemRandom).save())
            );
            return ExitCode::SUCCESS;
        }
        [address] if !address.starts_with('-') => address,
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    let Some(identity) = identity() else {
        eprintln!("{KEY} is not a key. `alkanet-relay new-key` prints one.");
        return ExitCode::FAILURE;
    };
    match TcpListener::bind(address).and_then(|listener| serve(&listener, identity)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("cannot listen on {address}: {error}");
            ExitCode::FAILURE
        }
    }
}

/// The key from the environment, or a new one. `None` if it is damaged.
fn identity() -> Option<RelayIdentity> {
    let Some(text) = env::var_os(KEY) else {
        println!("{KEY} is not set, so this relay has a new address each time it starts");
        return Some(RelayIdentity::create(&mut SystemRandom));
    };
    RelayIdentity::restore(&read_key(text.to_str()?)?).ok()
}

fn serve(listener: &TcpListener, identity: RelayIdentity) -> io::Result<()> {
    let address = listener.local_addr()?.to_string();
    println!("listening on {address}");
    println!("people enter: {}", with_key(&address, identity.public().0));
    println!("mailboxes are kept in memory and are lost when this stops");
    let mailboxes = Arc::new(Mutex::new(Mailboxes::new(Limits::default())));
    let calls = Arc::new(Calls::default());
    let open = Arc::new(AtomicUsize::new(0));
    let identity = Arc::new(identity);
    for connection in listener.incoming() {
        let Ok(connection) = connection else { continue };
        if open.fetch_add(1, Ordering::Relaxed) >= MAX_CONNECTIONS {
            open.fetch_sub(1, Ordering::Relaxed);
            continue;
        }
        let (mailboxes, open) = (Arc::clone(&mailboxes), Arc::clone(&open));
        let (identity, calls) = (Arc::clone(&identity), Arc::clone(&calls));
        thread::spawn(move || {
            // The other side hung up or sent nonsense. That is its problem, and not worth a log.
            let _ = answer(connection, &identity, (&mailboxes, &calls));
            open.fetch_sub(1, Ordering::Relaxed);
        });
    }
    Ok(())
}

fn answer(
    mut connection: TcpStream,
    identity: &RelayIdentity,
    (mailboxes, calls): (&Mutex<Mailboxes>, &Calls),
) -> io::Result<()> {
    connection.set_read_timeout(Some(PATIENCE))?;
    connection.set_write_timeout(Some(PATIENCE))?;
    let request = read(&mut connection, MAX_MESSAGE)?;
    let now = now();
    let mut pairing = None;
    let answer = identity.answer(&request, &mut SystemRandom, |request| {
        if let Ok(Request::Meet { token }) = Request::decode(request) {
            let (response, paired) = calls.meet(token, &connection);
            pairing = paired;
            return response.encode();
        }
        let mut mailboxes = mailboxes.lock().unwrap_or_else(PoisonError::into_inner);
        mailboxes.answer(request, now)
    });
    let answer = answer.map_err(|_| io::ErrorKind::InvalidData)?;
    write(&mut connection, &answer)?;
    if let Some(pairing) = pairing {
        calls.carry(pairing, connection);
    }
    Ok(())
}
