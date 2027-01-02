// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The first screen of a new account, for pictures. See ADR-0067.

use crate::pretended::Pretended;
use crate::scenes::INVITED;
use alkanet_messaging_ui::{Backend, Input, Refusal, Screen, Start, Starting, tr};

fn new(screen: &mut Screen) {
    let connect = Box::new(|_: &Start<'_>| -> Result<Box<dyn Backend>, Refusal> {
        Ok(Box::new(Pretended::default()))
    });
    *screen = Screen::new(connect, false, 12);
}

/// What someone fills in who got an invite from Ana.
fn fill_invite(screen: &mut Screen) {
    let [name, invite, inviter, _] = INVITED;
    screen.name = rune::TextEdit::new(name);
    screen.invite = rune::TextEdit::new(invite);
    screen.contact_name = rune::TextEdit::new(inviter);
}

pub fn tip(screen: &mut Screen) {
    new(screen);
    screen.tip = Some(Input::Relay);
}

pub fn with_relay(screen: &mut Screen) {
    new(screen);
    screen.starting = Starting::Relay;
}

pub fn invite(screen: &mut Screen) {
    new(screen);
    fill_invite(screen);
}

/// The invite is too old, after the press.
pub fn expired(screen: &mut Screen) {
    let connect = Box::new(|_: &Start<'_>| -> Result<Box<dyn Backend>, Refusal> {
        Err(Refusal::Invite(tr!("error.expired").to_owned()))
    });
    *screen = Screen::new(connect, false, 12);
    fill_invite(screen);
    let [.., passphrase] = INVITED;
    screen.passphrase.insert(passphrase);
    screen.repeated.insert(passphrase);
    screen.start(&mut rune::Tx::default());
}
