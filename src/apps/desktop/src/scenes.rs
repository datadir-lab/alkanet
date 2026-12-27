// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Screens with pretended people, for pictures: `--snap screen.png --scene chat`.

use crate::pretended::{Pretended, suggested};
use alkanet_crypto_core::Identity;
use alkanet_messaging_core::Way;
use alkanet_messaging_ui::words::WORDS;
use alkanet_messaging_ui::{Backend, Input, Panel, Refusal, Screen, Start};

/// A name, and how to get from an empty screen to the scene.
type Scene = (&'static str, fn(&mut Screen));

pub const SCENES: &[Scene] = &[
    ("chat", chat),
    ("blocked", |screen| {
        chat(screen);
        screen.open = Some(Identity([2; 33]));
    }),
    ("unconfirmed", |screen| {
        chat(screen);
        screen.open = Some(Identity([3; 33]));
    }),
    ("how-to-check", |screen| {
        chat(screen);
        screen.panel = Panel::HowToCheck;
    }),
    ("check", |screen| {
        chat(screen);
        screen.own_code = "0123456789".repeat(3);
        screen.panel = Panel::Check(Way::Call);
    }),
    ("different", |screen| {
        chat(screen);
        screen.panel = Panel::Different(Way::Call);
    }),
    ("direct", |screen| {
        chat(screen);
        screen.panel = Panel::Direct;
    }),
    ("me", |screen| {
        chat(screen);
        screen.name = rune::TextEdit::new("Ana");
        screen.panel = Panel::Me;
    }),
    ("about", |screen| {
        chat(screen);
        screen.own_name = rune::TextEdit::new("Ana");
        screen.panel = Panel::About;
    }),
    ("introduced", |screen| {
        chat(screen);
        screen.open = Some(Identity([5; 33]));
    }),
    ("introduce", |screen| {
        chat(screen);
        screen.panel = Panel::Introduce;
    }),
    ("introduce-to", |screen| {
        chat(screen);
        screen.panel = Panel::IntroduceTo(Identity([5; 33]));
        screen.first_name = rune::TextEdit::new("Ben from the garden");
        screen.tried = true;
    }),
    ("meet-first", |screen| meet(screen, "")),
    ("meet-second", |screen| meet(screen, "alkanet:pretended")),
    ("delete", |screen| {
        chat(screen);
        screen.panel = Panel::Delete;
    }),
    ("new", |screen| pretend(screen, false)),
    ("new-tip", |screen| {
        pretend(screen, false);
        screen.tip = Some(Input::Relay);
    }),
    ("new-problems", |screen| {
        pretend(screen, false);
        screen.relay = rune::TextEdit::new("relay.example:4600");
        screen.passphrase.insert("pretended");
        screen.tried = true;
    }),
    ("new-longer", |screen| {
        pretend(screen, false);
        screen.tried = true;
        let longer = WORDS.find_locale("en-XA");
        WORDS.set_locale(longer.unwrap_or_default());
    }),
    ("locked", |screen| pretend(screen, true)),
    ("request", |screen| {
        chat(screen);
        screen.open = Some(Identity([4; 33]));
        screen.revealed = screen.open;
    }),
    ("first", |screen| {
        *screen = pretended(true, true);
        let _ = screen.enter();
    }),
    ("new-chat", |screen| {
        chat(screen);
        screen.panel = Panel::New;
    }),
    ("invite", |screen| {
        chat(screen);
        screen.panel = Panel::Invite;
    }),
    ("new-invite", |screen| {
        chat(screen);
        screen.panel = Panel::NewInvite("alkanet:pretended".to_owned());
    }),
    ("use-invite", |screen| {
        chat(screen);
        screen.own_name = rune::TextEdit::new("Ana");
        screen.panel = Panel::UseInvite;
        screen.tried = true;
    }),
];

fn pretend(screen: &mut Screen, locked: bool) {
    *screen = pretended(locked, false);
}

fn pretended(locked: bool, is_alone: bool) -> Screen {
    let connect = Box::new(move |_: &Start<'_>| -> Result<Box<dyn Backend>, Refusal> {
        Ok(Box::new(Pretended { is_alone }))
    });
    Screen::new(connect, locked, 12)
}

fn chat(screen: &mut Screen) {
    pretend(screen, true);
    let _ = screen.enter();
    screen.open = Some(Identity([1; 33]));
    screen.refresh();
}

fn meet(screen: &mut Screen, invite: &str) {
    chat(screen);
    screen.contact_name = rune::TextEdit::new("Lena from the choir");
    screen.own_name = rune::TextEdit::new("Ana");
    screen.panel = Panel::Meet(suggested(invite));
}
