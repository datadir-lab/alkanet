// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A public address with the real relay, clients and encryption.

use e2e_tests::process::Program;

#[test]
fn a_stranger_asks_at_a_public_address_and_talks_once_accepted() {
    let mut relay = Program::start("alkanet-relay", &["127.0.0.1:0"]);
    let relay = relay.wait_for("people enter: ");
    let mut helpline = Program::start("alkanet-cli", &["Helpline", &relay]);
    helpline.type_line("public on");
    let address = helpline.wait_for("public address ");

    let name = "Ben";
    let mut guest = Program::start("alkanet-cli", &[name, &relay]);
    guest.type_line(&format!("ask Help {address} {name}"));
    guest.wait_for("contact Help");
    guest.type_line("send Help hello");
    guest.wait_for("error NotAccepted");
    let request = helpline.wait_for("request ");
    assert!(request.ends_with(name), "{request}");
    let (code, _) = request.split_once(':').expect("there is a code");
    helpline.type_line(&format!("welcome {code} {name}"));
    guest.wait_for("confirmed Help");
    guest.type_line("send Help Can you hear me?");
    let said = helpline.wait_for(&format!("from {name}: "));
    assert_eq!(said, "Can you hear me?");
    helpline.type_line(&format!("send {name} Yes"));
    assert_eq!(guest.wait_for("from Help: "), "Yes");

    helpline.type_line("public new");
    let newer = helpline.wait_for("public address ");
    assert_ne!(newer, address);
    let mut late = Program::start("alkanet-cli", &["Late", &relay]);
    late.type_line(&format!("ask Help {newer}"));
    late.wait_for("contact Help");
}
