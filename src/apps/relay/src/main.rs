// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A relay for direct connections. It keeps everything in memory and logs nothing about its users.

use alkanet_relays_core::{Limits, MAX_MESSAGE, Mailboxes};
use alkanet_routes_direct::{PATIENCE, read, write};
use std::env;
use std::io;
use std::net::{TcpListener, TcpStream};
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::SystemTime;

const USAGE: &str = "usage: alkanet-relay [host:port]    (default 127.0.0.1:4600)";
/// Further connections are closed at once, so that a flood cannot use up all memory.
const MAX_CONNECTIONS: usize = 512;

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let address = match arguments.as_slice() {
        [] => "127.0.0.1:4600",
        [address] if !address.starts_with('-') => address,
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    match TcpListener::bind(address).and_then(|listener| serve(&listener)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("cannot listen on {address}: {error}");
            ExitCode::FAILURE
        }
    }
}

fn serve(listener: &TcpListener) -> io::Result<()> {
    println!("listening on {}", listener.local_addr()?);
    println!("mailboxes are kept in memory and are lost when this stops");
    let mailboxes = Arc::new(Mutex::new(Mailboxes::new(Limits::default())));
    let open = Arc::new(AtomicUsize::new(0));
    for connection in listener.incoming() {
        let Ok(connection) = connection else { continue };
        if open.fetch_add(1, Ordering::Relaxed) >= MAX_CONNECTIONS {
            open.fetch_sub(1, Ordering::Relaxed);
            continue;
        }
        let (mailboxes, open) = (Arc::clone(&mailboxes), Arc::clone(&open));
        thread::spawn(move || {
            // The other side hung up or sent nonsense. That is its problem, and not worth a log.
            let _ = answer(connection, &mailboxes);
            open.fetch_sub(1, Ordering::Relaxed);
        });
    }
    Ok(())
}

fn answer(mut connection: TcpStream, mailboxes: &Mutex<Mailboxes>) -> io::Result<()> {
    connection.set_read_timeout(Some(PATIENCE))?;
    connection.set_write_timeout(Some(PATIENCE))?;
    let request = read(&mut connection, MAX_MESSAGE)?;
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    let now = now.map_or(0, |now| u64::try_from(now.as_millis()).unwrap_or(u64::MAX));
    let response = {
        let mut mailboxes = mailboxes.lock().unwrap_or_else(PoisonError::into_inner);
        mailboxes.answer(&request, now)
    };
    write(&mut connection, &response)
}
