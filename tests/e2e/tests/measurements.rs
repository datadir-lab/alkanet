// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What looking into mailboxes costs while no message arrives. These are measurements, not checks, so they run
//! only on request and print what they counted:
//!
//! `cargo test --package e2e-tests --test measurements -- --ignored --nocapture --test-threads 1`

use alkanet_messaging_core::{Request, State};
use alkanet_routes_core::Mode::{self, Fast, Private};
use e2e_tests::online::{Person, own_states, states};
use e2e_tests::process::Program;
use e2e_tests::sockets::{Counted, ask_and_count};
use e2e_tests::traffic::Traffic;
use e2e_tests::world::World;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};
use test_support::network::{Conditions, Node};

const HOUR: Duration = Duration::from_hours(1);
const DAY: Duration = Duration::from_hours(24);
/// Each of the two people looks about this often over real connections.
const REAL_LOOKS: u64 = 120;

/// Ana and Ben, who know each other, use different relays and write nothing.
fn ana_and_ben(mode: Mode) -> (World, Node, Node) {
    let mut world = World::new(1, Conditions::PERFECT);
    let relays = (world.add_relay(), world.add_relay());
    let ana = world.add_person("Ana", relays.0);
    let ben = world.add_person("Ben", relays.1);
    world.introduce(ana, ben);
    world.set_routes(ana, &[mode]);
    world.set_routes(ben, &[mode]);
    world.run_for(HOUR);
    (world, ana, ben)
}

#[test]
#[ignore = "measurement: run with --ignored"]
fn one_simulated_day_of_looking_into_mailboxes() {
    println!(
        "one simulated day, per person with one contact, no messages, bytes as sealed on the wire"
    );
    println!("mode    | requests | request bytes | answer bytes | bytes per request and answer");
    for mode in [Fast, Private] {
        let (mut world, _, _) = ana_and_ben(mode);
        world.traffic = Traffic::default();
        world.run_for(DAY);
        // Two people looked, each into the mailbox of their only contact.
        let Traffic {
            requests,
            request_bytes,
            answer_bytes,
            ..
        } = world.traffic;
        let (requests, request_bytes, answer_bytes) =
            (requests / 2, request_bytes / 2, answer_bytes / 2);
        println!(
            "{:7} | {requests:8} | {request_bytes:13} | {answer_bytes:12} | {} + {}",
            format!("{mode:?}"),
            request_bytes / requests,
            answer_bytes / requests
        );
    }
}

#[test]
#[ignore = "measurement: run with --ignored"]
fn looking_into_mailboxes_over_real_connections() {
    let mut relay = Program::start("alkanet-relay", &["127.0.0.1:0"]);
    let address = relay.wait_for("people enter: ");
    let counted = Arc::new(Mutex::new(Counted::default()));
    let start = |name| {
        let counted = Arc::clone(&counted);
        let connection = move |request: &Request| {
            let (answer, one) = ask_and_count(&request.relay, &request.bytes)?;
            *counted.lock().unwrap_or_else(PoisonError::into_inner) += one;
            Some(answer)
        };
        Person::start_with(name, &address, Fast, Box::new(connection))
    };
    let (ana, ben) = (start("Ana"), start("Ben"));
    let _ = ben.meet(&ana, "hello");
    ana.allow();
    ana.wait("Ana has it", |client| states(client) == [State::Received]);
    ana.reply("thanks");
    ben.wait("Ben knows", |client| {
        own_states(client) == [State::Delivered]
    });

    let total = |counted: &Mutex<Counted>| *counted.lock().unwrap_or_else(PoisonError::into_inner);
    let before = total(&counted);
    let began = Instant::now();
    while total(&counted).connections < before.connections + 2 * REAL_LOOKS {
        assert!(
            began.elapsed() < Duration::from_secs(600),
            "they stopped looking"
        );
        thread::park_timeout(Duration::from_millis(100));
    }
    let after = total(&counted);
    drop((ana, ben));
    report(&difference(after, before));
}

fn difference(after: Counted, before: Counted) -> Counted {
    Counted {
        connections: after.connections - before.connections,
        bytes_out: after.bytes_out - before.bytes_out,
        bytes_in: after.bytes_in - before.bytes_in,
        segments_out: after.segments_out - before.segments_out,
        segments_in: after.segments_in - before.segments_in,
    }
}

/// IPv4 and TCP with timestamps, as Linux sends them: 52 bytes, and 60 for the two segments that open a
/// connection.
fn headers(segments: u64, connections: u64) -> u64 {
    segments * 52 + connections * 8
}

#[expect(clippy::cast_precision_loss, reason = "counts are far below 2^52")]
fn report(counted: &Counted) {
    let Counted {
        connections,
        bytes_out,
        bytes_in,
        segments_out,
        segments_in,
    } = *counted;
    let per = |value: u64| value as f64 / connections as f64;
    let wire_out = bytes_out + headers(segments_out, connections);
    let wire_in = bytes_in + headers(segments_in, connections);
    println!("direct route, real relay on 127.0.0.1, {connections} looks counted by the system");
    println!("per look  | TCP payload | segments | with IPv4 and TCP headers");
    println!(
        "sent      | {:11.1} | {:8.2} | {:.1}",
        per(bytes_out),
        per(segments_out),
        per(wire_out)
    );
    println!(
        "received  | {:11.1} | {:8.2} | {:.1}",
        per(bytes_in),
        per(segments_in),
        per(wire_in)
    );
}
