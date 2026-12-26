// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The real relay and clients, over real connections on this computer.

use e2e_tests::process::Program;

#[test]
fn two_people_talk_through_a_relay() {
    let mut relay = Program::start("alkanet-relay", &["127.0.0.1:0"]);
    let address = relay.wait_for("listening on ");
    let mut ana = Program::start("alkanet-cli", &["Ana", &address]);
    let mut ben = Program::start("alkanet-cli", &["Ben", &address]);

    ana.type_line("invite");
    let invite = ana.wait_for("invite ");
    ben.type_line(&format!("accept Ana {invite}"));
    ana.wait_for("contact Ben");

    ana.type_line("send Ben Hello Ben! 🌿");
    assert_eq!(ben.wait_for("from Ana: "), "Hello Ben! 🌿");
    ana.wait_for("to Ben (delivered): Hello Ben! 🌿");
    ben.type_line("send Ana Hi");
    assert_eq!(ana.wait_for("from Ben: "), "Hi");

    ana.type_line("safety Ben");
    ben.type_line("safety Ana");
    assert_eq!(ana.wait_for("safety "), ben.wait_for("safety "));
}

#[test]
fn a_message_waits_while_the_reader_is_away_and_its_author_can_leave() {
    let mut relay = Program::start("alkanet-relay", &["127.0.0.1:0"]);
    let address = relay.wait_for("listening on ");
    let mut ana = Program::start("alkanet-cli", &["Ana", &address]);
    ana.type_line("invite");
    let invite = ana.wait_for("invite ");
    {
        let mut ben = Program::start("alkanet-cli", &["Ben", &address]);
        ben.type_line(&format!("accept Ana {invite}"));
        ben.type_line("send Ana I have to go");
        ben.wait_for("to Ana (sent): I have to go");
    }
    assert_eq!(ana.wait_for("from Ben: "), "I have to go");
}
