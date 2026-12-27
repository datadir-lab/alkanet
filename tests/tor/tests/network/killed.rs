// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A test run that is killed cannot clean up. Tor has to notice it.

use e2e_tests::process::Program;
use std::env;
use std::io::{ErrorKind, Read};
use std::net::TcpStream;
use std::path::Path;
use std::process::Command;
use tor_tests::PATIENCE;
use tor_tests::network::Network;
use tor_tests::program::run;

const HOLD: &str = "--hold";
const READY: &str = "holding";

/// This program starts itself with [`HOLD`]. It then starts Tor, and waits to be killed.
pub fn is_the_one_to_kill() -> bool {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [word, tor, settings] = arguments.as_slice() else {
        return false;
    };
    if word != HOLD {
        return false;
    }
    let mut tor = run(Path::new(tor), Path::new(settings));
    tor.wait_until(PATIENCE, |line| line.contains("Opened Socks listener"));
    println!("{READY}");
    let _ = std::io::stdin().read(&mut [0]);
    true
}

pub fn tor_stops_when_its_owner_is_killed(network: &Network) {
    let own = network.client("held");
    let mut command = Command::new(env::current_exe().expect("it runs"));
    command.arg(HOLD).arg(network.tor()).arg(&own.settings);
    let mut owner = Program::run(command);
    owner.set_patience(PATIENCE);
    owner.wait_for(READY);
    let mut tor = TcpStream::connect(("127.0.0.1", own.port)).expect("Tor runs");
    tor.set_read_timeout(Some(PATIENCE)).expect("it can");
    // This kills it, without any chance to stop Tor.
    drop(owner);
    let ended = tor.read(&mut [0]);
    let still_open = |error: &std::io::Error| {
        matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut)
    };
    assert!(!ended.is_err_and(|error| still_open(&error)), "Tor runs on");
    assert!(TcpStream::connect(("127.0.0.1", own.port)).is_err());
}
