// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What looking into mailboxes costs through Tor while no message arrives. A measurement, not a check: it runs
//! only with `--ignored`, and prints what the Tor program of the people counted.

use alkanet_messaging_core::{Request, State};
use alkanet_relays_core::MAX_MESSAGE;
use alkanet_routes_core::Mode;
use alkanet_routes_direct::exchange;
use alkanet_routes_tor::Tor;
use e2e_tests::online::{Person, own_states, states};
use e2e_tests::relay::Relay;
use e2e_tests::tor::Paths;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};
use tor_tests::PATIENCE;
use tor_tests::control::{Traffic, traffic};
use tor_tests::network::Network;
use tor_tests::service::serve;

/// Each of the two people looks about this often. Together that takes longer than the ten minutes after which Tor
/// builds new circuits, so their cost is in the result.
const LOOKS: u64 = 60;
const NAME: &str = "counted";

pub fn looking_into_mailboxes_through_tor(network: &Network) {
    let (own, control) = network.counted_client(NAME);
    let mut program = network.run(&own.settings);
    program.wait_until(PATIENCE, |line| line.contains("Bootstrapped 100%"));
    let counters = || traffic(control, &network.folder().join(NAME));
    let (service, relay) = (network.service(), Relay::default());
    let address = relay.address(&service.address);
    serve(service, relay, Paths::default());
    let (tor, looks) = (Arc::new(Tor::new(own.port)), Arc::new(AtomicU64::new(0)));
    let start = |name| {
        let (tor, looks) = (Arc::clone(&tor), Arc::clone(&looks));
        let connection = move |request: &Request| {
            let mut connection = tor.connect(&request.relay, &request.lane.0).ok()?;
            let answer = exchange(&mut connection, &request.bytes, MAX_MESSAGE).ok()?;
            looks.fetch_add(1, Ordering::Relaxed);
            Some(answer)
        };
        Person::start_with(name, &address, Mode::Private, Box::new(connection))
    };
    let (ana, ben) = (start("Ana"), start("Ben"));
    let _ = ben.meet(&ana, "hello");
    ana.allow();
    ana.wait("Ana has it", |client| states(client) == [State::Received]);
    ana.reply("thanks");
    ben.wait("Ben knows", |client| {
        own_states(client) == [State::Delivered]
    });

    let (before, first, began) = (counters(), looks.load(Ordering::Relaxed), Instant::now());
    while looks.load(Ordering::Relaxed) < first + 2 * LOOKS {
        assert!(
            began.elapsed() < Duration::from_mins(30),
            "they stopped looking"
        );
        thread::park_timeout(Duration::from_millis(500));
    }
    let (after, counted, took) = (
        counters(),
        looks.load(Ordering::Relaxed) - first,
        began.elapsed(),
    );
    drop((ana, ben));
    // The same time without looking. Tor fetches the list of relays and keeps its connections alive anyway.
    let idle = counters();
    let quiet = Instant::now();
    while quiet.elapsed() < took {
        thread::park_timeout(took.saturating_sub(quiet.elapsed()));
    }
    report(
        counted,
        took,
        minus(minus(after, before), minus(counters(), idle)),
    );
}

fn minus(after: Traffic, before: Traffic) -> Traffic {
    Traffic {
        read: after.read.saturating_sub(before.read),
        written: after.written.saturating_sub(before.written),
    }
}

#[expect(clippy::cast_precision_loss, reason = "counts are far below 2^52")]
fn report(looks: u64, took: Duration, traffic: Traffic) {
    let per = |bytes: u64| bytes as f64 / looks as f64;
    println!(
        "Tor, test network on this computer, {looks} looks in {} s, minus as long without looks",
        took.as_secs()
    );
    println!(
        "per look  | written {:.0} bytes | read {:.0} bytes | as Tor counts them, with TLS, without TCP/IP",
        per(traffic.written),
        per(traffic.read)
    );
}
