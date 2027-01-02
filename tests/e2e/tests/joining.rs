// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A newcomer who starts from an invite, with the real relay and clients. See ADR-0067.

use e2e_tests::process::Program;

#[test]
fn a_newcomer_starts_from_an_invite_and_talks_over_one_relay() {
    let mut relay = Program::start("alkanet-relay", &["127.0.0.1:0"]);
    let address = relay.wait_for("people enter: ");
    let mut ana = Program::start("alkanet-cli", &["Ana", &address]);
    ana.type_line("invite Ben");
    let invite = ana.wait_for("invite ");

    // Ben knows no relay, only the invite.
    let mut ben = Program::start("alkanet-cli", &["Ben", &invite]);
    ben.wait_for("note: you use the relay of whoever invited you");
    ana.wait_for("request Ben: ");
    ana.type_line("allow Ben");
    ana.wait_for("confirmed Ben");
    ben.wait_for("confirmed inviter");

    ben.type_line("send inviter Thanks for the invite");
    assert_eq!(ana.wait_for("from Ben: "), "Thanks for the invite");
    ana.type_line("send Ben Welcome");
    assert_eq!(ben.wait_for("from inviter: "), "Welcome");
}
