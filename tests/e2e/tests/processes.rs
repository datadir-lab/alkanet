// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The real relay and clients, over real connections on this computer.

use alkanet_routes_core::Mode;
use e2e_tests::process::{Program, after_a_quiet_time};
use e2e_tests::relay::Relay;
use e2e_tests::tor::{Paths, onion, serve_tor};
use std::net::TcpListener;

#[test]
fn two_people_talk_through_a_relay() {
    let mut relay = Program::start("alkanet-relay", &["127.0.0.1:0"]);
    let address = relay.wait_for("people enter: ");
    let mut ana = Program::start("alkanet-cli", &["Ana", &address]);
    let mut ben = Program::start("alkanet-cli", &["Ben", &address]);

    ana.type_line("invite Ben");
    let invite = ana.wait_for("invite ");
    ben.type_line(&format!("accept Ana {invite}"));
    ana.wait_for("contact Ben");
    ana.wait_for("request Ben: ");
    ana.type_line("allow Ben");
    ana.wait_for("confirmed Ben");
    ben.wait_for("confirmed Ana");

    ana.type_line("send Ben Hello Ben! 🌿");
    assert_eq!(ben.wait_for("from Ana: "), "Hello Ben! 🌿");
    ben.type_line("send Ana Hi");
    // The receipt goes along with the reply (ADR-0032), in an envelope of its own that may arrive first.
    let reply = ana.wait_for_each(&["from Ben: ", "to Ben (delivered): "]);
    assert_eq!(reply, ["Hi", "Hello Ben! 🌿"]);

    ben.type_line("code");
    let code = ben.wait_for("code ");
    ana.type_line(&format!("check Ben together {code}"));
    ana.wait_for("checked Ben");
    ana.type_line("code");
    let own = ana.wait_for("code ");
    ana.type_line(&format!("check Ben together {own}"));
    ana.wait_for("error this is your own code");
}

#[test]
fn a_message_waits_while_the_reader_is_away_and_its_author_can_leave() {
    let mut relay = Program::start("alkanet-relay", &["127.0.0.1:0"]);
    let address = relay.wait_for("people enter: ");
    let mut ana = Program::start("alkanet-cli", &["Ana", &address]);
    ana.type_line("invite Ben");
    let invite = ana.wait_for("invite ");
    {
        let mut ben = Program::start("alkanet-cli", &["Ben", &address]);
        ben.type_line(&format!("accept Ana {invite}"));
        ben.type_line("send Ana I have to go");
        ben.wait_for("to Ana (sent): I have to go");
    }
    ana.wait_for("request Ben: ");
    ana.type_line("allow Ben");
    assert_eq!(ana.wait_for("from Ben: "), "I have to go");
}

#[test]
fn a_killed_client_continues_where_it_was() {
    let folder = std::env::temp_dir().join(format!("alkanet-cli-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let path = folder.to_str().expect("the path is text");
    let mut relay = Program::start("alkanet-relay", &["127.0.0.1:0"]);
    let address = relay.wait_for("people enter: ");
    let start = |passphrase: &str| {
        let mut ana = Program::start("alkanet-cli", &["Ana", &address, path]);
        ana.type_line(passphrase);
        ana
    };
    let mut ana = start("four dry herbs");
    ana.wait_for("opened Ana");
    ana.type_line("invite Ben");
    let invite = ana.wait_for("invite ");
    let mut ben = Program::start("alkanet-cli", &["Ben", &address]);
    ben.type_line(&format!("accept Ana {invite}"));
    ana.wait_for("contact Ben");
    // This kills it, without any chance to clean up.
    drop(ana);

    ben.type_line("send Ana Are you back?");
    start("another passphrase").wait_for("error Locked");
    let mut ana = start("four dry herbs");
    ana.wait_for("contact Ben");
    ana.wait_for("request Ben: ");
    ana.type_line("allow Ben");
    assert_eq!(ana.wait_for("from Ben: "), "Are you back?");
    ana.type_line("send Ben yes");
    // The confirmation and the reply with the receipt land in a mailbox of Ben that may have been quiet since he
    // wrote, so his next look may wait for the longest pause (ADR-0057).
    ben.wait_for_within(
        after_a_quiet_time(Mode::Fast),
        "to Ana (delivered): Are you back?",
    );
    ana.type_line("delete Ben");
    ana.wait_for("deleted Ben");
    drop(ana);
    let mut ana = start("four dry herbs");
    ana.wait_for("opened Ana");
    ana.type_line("check Ben call 1");
    ana.wait_for("error no contact is called Ben");
    drop(ana);
    std::fs::remove_dir_all(&folder).expect("nothing uses the folder any more");
}

#[test]
fn two_people_talk_through_tor_and_one_of_them_leaves_it() {
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let number = port.port().to_string();
    let server = Relay::default();
    let relay = server.address(&onion());
    let start = |name| {
        let variables = [("ALKANET_TOR_PORT", number.as_str())];
        Program::start_with("alkanet-cli", &[name, &relay], &variables)
    };
    let (mut ana, mut ben) = (start("Ana"), start("Ben"));
    ana.wait_for("note: new contacts are reached through Tor");
    ana.type_line("invite Ben");
    let invite = ana.wait_for("invite ");
    ana.wait_for("error Tor does not run on this computer");
    ben.type_line(&format!("accept Ana {invite}"));
    ben.type_line("send Ana hello");
    ben.wait_for("to Ana (waiting): hello");

    serve_tor(TcpListener::bind(port).unwrap(), server, Paths::default());
    ana.wait_for("tor answers");
    ana.wait_for("request Ben: ");
    ana.type_line("allow Ben");
    ana.wait_for("from Ben: hello");
    ana.type_line("send Ben hi");
    // The confirmation and the reply with the receipt land in a mailbox of Ben that may have been quiet since he
    // wrote, so his next look may wait for the longest pause (ADR-0057).
    ben.wait_for_within(
        after_a_quiet_time(Mode::Private),
        "to Ana (delivered): hello",
    );
    ben.type_line("mode Ana fast");
    ben.wait_for("mode Ana Fast");
    // The only address of this relay is an onion address, so it is still reached through Tor.
    ben.type_line("send Ana again");
    ana.wait_for("from Ben: again");
}

#[test]
fn a_relay_without_an_onion_address_is_named_as_the_reason_for_waiting() {
    let mut relay = Program::start("alkanet-relay", &["127.0.0.1:0"]);
    let address = relay.wait_for("people enter: ");
    let mut ana = Program::start("alkanet-cli", &["Ana", &address]);
    ana.wait_for("note: new contacts are reached directly");
    ana.type_line("invite Ben");
    let invite = ana.wait_for("invite ");
    let mut ben = Program::start("alkanet-cli", &["Ben", &address]);
    ben.type_line(&format!("accept Ana {invite}"));
    ana.wait_for("request Ben: ");
    ana.type_line("allow Ben");
    ben.wait_for("confirmed Ana");
    ben.type_line("mode Ana private");
    ben.wait_for("mode Ana Private, but messages wait: their relay has no onion address");
    ben.type_line("send Ana secret");
    ben.wait_for("to Ana (waiting): secret");
}
