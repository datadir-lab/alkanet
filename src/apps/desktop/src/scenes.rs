// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Screens with pretended people, for pictures: `--snap screen.png --scene chat`.

use alkanet_crypto_core::Identity;
use alkanet_envelope_core::EventId;
use alkanet_messaging_core::{Message, Obstacle, Standing, State};
use alkanet_messaging_ui::{Backend, Chat, Panel, Screen};
use alkanet_routes_core::Mode;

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
    ("safety", |screen| {
        chat(screen);
        screen.panel = Panel::Safety("0123456789".repeat(6));
    }),
    ("direct", |screen| {
        chat(screen);
        screen.panel = Panel::Direct;
    }),
    ("delete", |screen| {
        chat(screen);
        screen.panel = Panel::Delete;
    }),
    ("new", |screen| start(screen, false)),
    ("locked", |screen| start(screen, true)),
    ("use-invite", |screen| {
        chat(screen);
        screen.panel = Panel::UseInvite;
        screen.problem = Some("This is not a complete invite.".to_owned());
    }),
];

const TALK: [(&str, State); 6] = [
    ("Are you coming to the garden on Sunday?", State::Received),
    ("Yes! I will bring the tomato plants 🍅", State::Delivered),
    (
        "Great. Please also bring the long hose, because the short one does not reach the beds at the \
         back, and nobody knows where the other one went.",
        State::Received,
    ),
    ("Will do", State::Delivered),
    ("What time?", State::Sent),
    ("I am at the gate", State::Waiting),
];

fn start(screen: &mut Screen, locked: bool) {
    *screen = Screen::new(Box::new(|_| Ok(Box::new(Pretended))), locked);
    screen.passphrase.insert("pretended words");
    screen.problem = Some("This passphrase does not open your chats.".to_owned());
}

fn chat(screen: &mut Screen) {
    *screen = Screen::new(Box::new(|_| Ok(Box::new(Pretended))), true);
    screen.start();
    screen.refresh();
}

struct Pretended;

impl Backend for Pretended {
    fn chats(&self) -> Vec<Chat> {
        let message = |(at, (text, state)): (u64, &(&str, State))| Message {
            id: EventId([0; 16]),
            at,
            text: (*text).to_owned(),
            state: *state,
        };
        let chat = |(number, name): (u8, &str), talk: &[(&str, State)]| Chat {
            with: Identity([number; 33]),
            name: name.to_owned(),
            messages: (0..).zip(talk).map(message).collect(),
            unreadable: 0,
            mode: if number == 2 {
                Mode::Fast
            } else {
                Mode::Private
            },
            obstacle: (number == 3).then_some(Obstacle::TheirRelay),
            standing: match number {
                1 => Standing::Confirmed,
                2 => Standing::Blocked,
                _ => Standing::Unconfirmed,
            },
        };
        vec![
            chat((1, "Ben"), &TALK),
            chat((2, "Chidi"), &TALK[1..2]),
            chat((3, "Garden group host"), &[]),
        ]
    }

    fn invite(&mut self) -> Result<String, String> {
        Ok("alkanet:pretended".to_owned())
    }

    fn accept(&mut self, _: &str, _: &str) -> Result<Identity, String> {
        Err("Nobody is real here.".to_owned())
    }

    fn write(&mut self, _: Identity, _: &str) -> Result<(), String> {
        Ok(())
    }

    fn safety_number(&mut self, _: Identity) -> Result<String, String> {
        Err("Nobody is real here.".to_owned())
    }

    fn set_mode(&mut self, _: Identity, _: Mode) -> Result<(), String> {
        Ok(())
    }

    fn is_tor_missing(&self) -> bool {
        true
    }

    fn forget(&mut self, _: Identity) -> Result<(), String> {
        Ok(())
    }

    fn problem(&self) -> Option<String> {
        None
    }
}
