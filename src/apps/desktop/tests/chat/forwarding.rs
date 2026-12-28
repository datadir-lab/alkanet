// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Forwarding through the screen. See ADR-0047.

use crate::app::{App, become_contacts, start_relay};
use crate::notes::say;
use alkanet_messaging_ui::Panel;

/// Ben knows Ana and Eve, who do not know each other.
fn three() -> [App; 3] {
    let relay = start_relay();
    let [mut ana, mut ben, mut eve] = ["Ana", "Ben", "Eve"].map(|name| App::start(name, &relay));
    become_contacts((&mut ben, "Ben"), (&mut ana, "Ana"));
    become_contacts((&mut ben, "Ben"), (&mut eve, "Eve"));
    [ana, ben, eve]
}

/// The number of a chat in the list to choose from.
fn place(app: &App, name: &str) -> String {
    let place = app
        .runtime
        .state
        .chats
        .iter()
        .position(|chat| chat.name == name);
    format!("receiver-{}", place.expect("they are a contact"))
}

#[test]
fn a_message_is_forwarded_to_someone_else() {
    let [mut ana, mut ben, mut eve] = three();
    ben.choose("Ana");
    say(&mut ana, &mut ben, "the bridge is closed");
    ben.press("more");
    ben.press("forward");
    assert!(
        ben.runtime.find("forward-now").is_none(),
        "nobody is chosen"
    );
    let eve_in_list = place(&ben, "Eve");
    ben.press(&eve_in_list);
    ben.press(&eve_in_list);
    assert!(ben.runtime.find("forward-now").is_none(), "{}", ben.seen());
    ben.press(&eve_in_list);
    ben.press("forward-now");
    assert_eq!(ben.runtime.state.panel, Panel::Chat);
    assert_eq!(ben.runtime.state.open_chat().unwrap().name, "Eve");
    eve.wait_for("forwarded");
    assert_eq!(eve.texts(), ["the bridge is closed"]);
    assert!(ana.runtime.find("forwarded").is_none(), "nobody tells Ana");
}
