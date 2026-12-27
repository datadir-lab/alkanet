// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The Tor program that comes with the app. See ADR-0029.

use alkanet_crypto_signal::sha256;
use alkanet_messaging_core::State;
use alkanet_messaging_disk::holds_exactly;
use alkanet_routes_tor::{Own, Tor, pinned};
use e2e_tests::online::{Person, own_states, states};
use e2e_tests::relay::Relay;
use e2e_tests::tor::Paths;
use std::process::Command;
use std::sync::Arc;
use tor_tests::network::Network;
use tor_tests::service::serve;
use tor_tests::suite::retry;
use tor_tests::{PATIENCE, connections};

/// As the apps start it, but on the private network.
fn own(network: &Network) -> Arc<Tor> {
    Arc::new(Tor::own(Own {
        folder: network
            .tor()
            .parent()
            .expect("it is in a folder")
            .to_owned(),
        data: network.folder().join("own"),
        is_genuine: Box::new(|folder| holds_exactly(folder, &pinned(), sha256)),
        more: network.options(),
    }))
}

pub fn our_own_tor_starts_when_needed_survives_a_crash_and_stops_with_us(network: &Network) {
    let (service, relay) = (network.service(), Relay::default());
    let address = relay.address(&service.address);
    serve(service, relay, Paths::default());
    let tor = own(network);
    assert_eq!(tor.process(), None, "nobody needed it yet");
    let (ana, ben) = (
        Person::start("Ana", &address, &tor),
        Person::start("Ben", &address, &tor),
    );
    let ana_id = ben.meet(&ana, "first");
    ana.allow();
    ana.wait("Ana has it", |client| states(client) == [State::Received]);
    ana.reply("thanks");
    ben.wait("Ben knows", |client| {
        own_states(client) == [State::Delivered]
    });

    let first = tor.process().expect("it runs");
    assert_ne!(connections::of(&[first]), [], "it listens");
    kill(first);
    let written = ben
        .device
        .act(|client, moment| client.write(ana_id, "second", moment));
    written.expect("they are contacts");
    let both = [State::Delivered, State::Delivered];
    let received = |client: &_| {
        states(client)
            .iter()
            .filter(|one| **one == State::Received)
            .count()
    };
    ana.wait("Ana has both", |client| received(client) == 2);
    ana.reply("thanks again");
    ben.wait("Ben knows both", |client| own_states(client) == both);
    let second = tor.process().expect("it runs again");
    assert_ne!(first, second);
    assert_ne!(connections::of(&[second]), [], "it listens");

    // The devices may still be waiting for an answer. The last one that uses Tor stops it.
    drop((ana, ben, tor));
    retry("Tor stops with us", PATIENCE, || {
        connections::of(&[second]).is_empty().then_some(())
    });
}

fn kill(process: u32) {
    let number = process.to_string();
    let mut command = if cfg!(windows) {
        let mut command = Command::new("taskkill");
        command.args(["/F", "/PID", &number]);
        command
    } else {
        let mut command = Command::new("kill");
        command.args(["-9", &number]);
        command
    };
    let output = command.output().expect("the system can stop programs");
    assert!(output.status.success());
}
