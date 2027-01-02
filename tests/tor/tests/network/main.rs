// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0028 and ADR-0029: private mode works with the official Tor program, on a private network.
//!
//! One network starts, all tests run on it, and it is stopped, also when a test fails.

mod calls;
mod chats;
mod killed;
mod measurements;
mod own;
mod safety;

use std::process::ExitCode;
use tor_tests::network::Network;
use tor_tests::suite::{Test, run};

/// The name of a test is the one of its function.
macro_rules! test {
    ($module:ident::$name:ident) => {
        (stringify!($name), $module::$name)
    };
}

const TOGETHER: &[Test] = &[
    test!(chats::two_people_talk_and_each_mailbox_has_its_own_circuit),
    test!(chats::messages_wait_while_tor_is_off),
    test!(chats::two_people_talk_with_the_command_line_client),
    test!(safety::tor_keeps_lanes_apart),
    test!(safety::tor_refuses_everything_but_onion_services),
    test!(own::our_own_tor_starts_when_needed_survives_a_crash_and_stops_with_us),
    test!(killed::tor_stops_when_its_owner_is_killed),
    test!(calls::a_call_crosses_tor_and_reports_its_delay),
];

/// Measurements, not checks. They run instead of the tests, and only with `--ignored`.
const MEASUREMENTS: &[Test] = &[test!(measurements::looking_into_mailboxes_through_tor)];

/// Looks at all connections, so it runs while the others are still open.
const AFTERWARDS: &[Test] = &[test!(safety::nothing_left_this_computer)];

fn main() -> ExitCode {
    if killed::is_the_one_to_kill() {
        return ExitCode::SUCCESS;
    }
    let network = Network::start();
    println!("the network is ready");
    let failed = if std::env::args().any(|word| word == "--ignored") {
        run(MEASUREMENTS, &network)
    } else {
        let mut failed = run(TOGETHER, &network);
        failed.extend(run(AFTERWARDS, &network));
        failed
    };
    if !failed.is_empty() {
        println!("failed: {}", failed.join(", "));
        println!(
            "The Tor program of the onion services said:\n{}",
            network.services_said()
        );
    }
    network.stop(&failed);
    println!("the network is stopped, {} tests failed", failed.len());
    if failed.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
