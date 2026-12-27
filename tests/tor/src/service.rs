// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Onion services of the network, and relays behind them.

use e2e_tests::relay::Relay;
use e2e_tests::tor::{Paths, answer};
use std::io::Read;
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;

/// An onion service, and where its connections arrive.
#[derive(Debug)]
pub struct Service {
    /// Host and port.
    pub address: String,
    pub listener: TcpListener,
}

/// Runs a relay behind the service, and notes which mailbox each circuit is used for. It ends with this process.
pub fn serve(service: Service, relay: Relay, paths: Paths) {
    thread::spawn(move || {
        for connection in service.listener.incoming().map_while(Result::ok) {
            let (relay, paths) = (relay.clone(), Arc::clone(&paths));
            thread::spawn(move || {
                let mut connection = connection;
                let circuit = circuit(&mut connection)?;
                answer(connection, &relay, circuit, &paths)
            });
        }
    });
}

/// The circuit of a connection, from the line that Tor puts before it: `PROXY TCP6 <circuit> …`.
pub fn circuit(connection: &mut TcpStream) -> Option<Vec<u8>> {
    let mut line = Vec::new();
    while line.last() != Some(&b'\n') {
        let mut byte = [0];
        connection.read_exact(&mut byte).ok()?;
        line.extend(byte);
    }
    let line = String::from_utf8(line).ok()?;
    let circuit = line.strip_prefix("PROXY TCP6 ")?.split(' ').next()?;
    Some(circuit.as_bytes().to_vec())
}
