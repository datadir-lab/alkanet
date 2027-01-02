// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! How people become contacts through the screen.

use crate::app::App;
use crate::relay::start_relay;
use alkanet_messaging_core::Standing;
use alkanet_messaging_ui::Panel;

/// Ana and Ben, after Ben used Ana's invite.
pub fn ana_and_ben() -> (App, App) {
    let relay = start_relay();
    let (mut ana, mut ben) = (App::start("Ana", &relay), App::start("Ben", &relay));
    become_contacts((&mut ana, "Ana"), (&mut ben, "Ben"));
    (ana, ben)
}

/// An invite for someone with this name.
pub fn make_invite(app: &mut App, name: &str) -> String {
    app.press("new-chat");
    app.press("invite");
    app.fill("guest-name", name);
    app.press("make-invite");
    let Panel::NewInvite(invite) = app.runtime.state.panel.clone() else {
        panic!("the invite is shown");
    };
    app.press("done");
    invite
}

/// The second one uses an invite of the first one.
pub fn become_contacts((ana, ana_name): (&mut App, &str), (ben, ben_name): (&mut App, &str)) {
    let before = ana.runtime.state.chats.len();
    let invite = make_invite(ana, ben_name);
    ben.press("new-chat");
    ben.press("use-invite");
    ben.fill("contact-name", ana_name);
    ben.fill("invite-field", &invite);
    ben.press("add");
    ana.wait("someone used the invite", |screen| {
        screen.chats.len() > before
    });
    ana.choose(ben_name);
    ana.press("allow");
    ben.choose(ana_name);
    ben.wait("they know each other", |screen| {
        screen
            .open_chat()
            .is_some_and(|chat| chat.standing == Standing::Confirmed)
    });
}
