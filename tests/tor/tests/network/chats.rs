// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Whole conversations.

use alkanet_messaging_core::{Client, State};
use alkanet_routes_tor::Tor;
use e2e_tests::online::{Person, own_states, states};
use e2e_tests::process::Program;
use e2e_tests::relay::Relay;
use e2e_tests::tor::Paths;
use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::net::TcpListener;
use std::sync::Arc;
use tor_tests::network::Network;
use tor_tests::service::serve;

/// The relay has a direct address as well, where a trap notices every attempt.
pub fn two_people_talk_and_each_mailbox_has_its_own_circuit(network: &Network) {
    let trap = TcpListener::bind("127.0.0.1:0").expect("a port is free");
    trap.set_nonblocking(true).expect("it can");
    let direct = trap.local_addr().expect("it listens");
    let (service, relay, paths) = (network.service(), Relay::default(), Paths::default());
    let address = relay.address(&format!("{direct},{}", service.address));
    serve(service, relay, Arc::clone(&paths));
    let tor = Arc::new(Tor::new(network.port));
    let (ana, ben) = (
        Person::start("Ana", &address, &tor),
        Person::start("Ben", &address, &tor),
    );
    let _ = ben.meet(&ana, "over the real Tor");
    ana.allow();
    ana.wait("Ana has it", |client| states(client) == [State::Received]);
    ana.reply("thanks");
    ben.wait("Ben knows", |client| {
        own_states(client) == [State::Delivered]
    });

    let nobody = trap.accept().expect_err("nobody came directly");
    assert_eq!(nobody.kind(), ErrorKind::WouldBlock);
    let mut mailboxes: BTreeMap<_, BTreeSet<_>> = BTreeMap::new();
    for (circuit, mailbox) in paths.lock().expect("nobody panics").iter().cloned() {
        mailboxes.entry(circuit).or_default().insert(mailbox);
    }
    assert!(
        mailboxes.values().all(|used| used.len() == 1),
        "{mailboxes:?}"
    );
    let different: BTreeSet<_> = mailboxes.values().flatten().collect();
    assert_eq!(different.len(), 2, "one mailbox for each direction");
}

pub fn messages_wait_while_tor_is_off(network: &Network) {
    let (service, relay) = (network.service(), Relay::default());
    let address = relay.address(&service.address);
    serve(service, relay, Paths::default());
    let own = network.client("late");
    let tor = Arc::new(Tor::new(own.port));
    let (ana, ben) = (
        Person::start("Ana", &address, &tor),
        Person::start("Ben", &address, &tor),
    );
    let ana_id = ben.meet(&ana, "first");
    ben.wait("Ben tried", |_| !tor.is_running());
    assert_eq!(ben.device.act(|client, _| states(client)), [State::Waiting]);

    let running = network.run(&own.settings);
    ana.allow();
    ana.wait("Ana has it", |client| states(client) == [State::Received]);
    ana.reply("thanks");
    ben.wait("Ben knows", |client| {
        own_states(client) == [State::Delivered]
    });
    drop(running);
    let written = ben
        .device
        .act(|client, moment| client.write(ana_id, "second", moment));
    written.expect("they are contacts");
    ben.wait("Ben tried again", |_| !tor.is_running());
    let both = [State::Delivered, State::Waiting];
    assert_eq!(ben.device.act(|client, _| own_states(client)), both);

    let _running = network.run(&own.settings);
    let both = [State::Delivered, State::Delivered];
    let has_both = |client: &Client<_>| {
        states(client)
            .iter()
            .filter(|one| **one == State::Received)
            .count()
            == 2
    };
    ana.wait("Ana has both", has_both);
    ana.reply("thanks again");
    ben.wait("Ben knows both", |client| own_states(client) == both);
}

pub fn two_people_talk_with_the_command_line_client(network: &Network) {
    let (service, relay) = (network.service(), Relay::default());
    let address = relay.address(&service.address);
    serve(service, relay, Paths::default());
    let port = network.port.to_string();
    let start = |name| {
        let variables = [("ALKANET_TOR_PORT", port.as_str())];
        let mut program = Program::start_with("alkanet-cli", &[name, &address], &variables);
        program.set_patience(tor_tests::PATIENCE);
        program
    };
    let (mut ana, mut ben) = (start("Ana"), start("Ben"));
    ana.wait_for("note: new contacts are reached through Tor");
    ana.type_line("invite Ben");
    let invite = ana.wait_for("invite ");
    ben.type_line(&format!("accept Ana {invite}"));
    ana.wait_for("request Ben");
    ana.type_line("allow Ben");
    ben.wait_for("confirmed Ana");
    ben.type_line("send Ana hello");
    ana.wait_for("from Ben: hello");
    ana.type_line("send Ben hi");
    ben.wait_for("to Ana (delivered): hello");
}
