// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Screens with pretended people, for pictures: `--snap screen.png --scene chat`.

use alkanet_crypto_core::Identity;
use alkanet_envelope_core::{Address, EventId};
use alkanet_messaging_core::{
    Compared, Doubt, Message, Names, Obstacle, Standing, State, Suggestion, Way,
};
use alkanet_messaging_ui::words::WORDS;
use alkanet_messaging_ui::{Backend, Chat, Input, Panel, Screen, Unused};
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

fn pretend(screen: &mut Screen, locked: bool) {
    *screen = Screen::new(Box::new(|_| Ok(Box::new(Pretended))), locked, 12);
}

fn chat(screen: &mut Screen) {
    pretend(screen, true);
    let _ = screen.enter();
    screen.refresh();
}

/// Someone whom a contact wants us to meet.
fn suggested(invite: &str) -> Suggestion {
    Suggestion {
        number: [0; 16],
        name: "Lena from the choir".to_owned(),
        invite: invite.to_owned(),
    }
}

fn meet(screen: &mut Screen, invite: &str) {
    chat(screen);
    screen.contact_name = rune::TextEdit::new("Lena from the choir");
    screen.own_name = rune::TextEdit::new("Ana");
    screen.panel = Panel::Meet(suggested(invite));
}

pub struct Pretended;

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
            claimed: if number == 4 { "Bеn" } else { "" }.to_owned(),
            doubts: Vec::from_iter((number == 4).then(|| Doubt::Resembles("Ben".to_owned()))),
            messages: (0..).zip(talk).map(message).collect(),
            unreadable: 0,
            receipts: true,
            introduced_by: (number == 5).then_some(Identity([1; 33])),
            suggestions: Vec::from_iter((number == 1).then(|| suggested(""))),
            told: (number != 2).then(|| if number == 1 { "Ana" } else { "" }.to_owned()),
            checked: None,
            mode: if number == 2 {
                Mode::Fast
            } else {
                Mode::Private
            },
            obstacle: (number == 3).then_some(Obstacle::TheirRelay),
            standing: match number {
                1 | 5 => Standing::Confirmed,
                2 => Standing::Blocked,
                4 => Standing::Requested,
                _ => Standing::Unconfirmed,
            },
        };
        vec![
            chat((1, "Ben"), &TALK),
            chat((2, "Chidi"), &TALK[1..2]),
            chat((3, "Garden group host"), &[]),
            chat((4, "Dana"), &[]),
            chat((5, "Omar"), &TALK[..1]),
        ]
    }

    fn me(&self) -> String {
        "Ana".to_owned()
    }

    fn invites(&self) -> Vec<Unused> {
        let unused = |(name, days): (&str, u64)| Unused {
            address: Address([0; 32]),
            name: name.to_owned(),
            days,
            spoiled: days == 1,
        };
        [("Omar", 13), ("Lara from the library", 1)]
            .map(unused)
            .into()
    }

    fn withdraw(&mut self, _: Address) -> Result<(), String> {
        Ok(())
    }

    fn allow(&mut self, _: Identity) -> Result<(), String> {
        Ok(())
    }

    fn invite(&mut self, _: &str) -> Result<String, String> {
        Ok("alkanet:pretended".to_owned())
    }

    fn accept(&mut self, _: Names<'_>, _: &str) -> Result<Identity, String> {
        Err("Nobody is real here.".to_owned())
    }

    fn write(&mut self, _: Identity, _: &str) -> Result<(), String> {
        Ok(())
    }

    fn code(&self) -> Result<String, String> {
        Ok("0123456789".repeat(3))
    }

    fn compare(&mut self, _: Identity, _: &str, _: Way) -> Result<Compared, String> {
        Ok(Compared::Different)
    }

    fn set_mode(&mut self, _: Identity, _: Mode) -> Result<(), String> {
        Ok(())
    }

    fn rename(&mut self, _: &str) {}

    fn tell_name(&mut self, _: Identity, _: &str) -> Result<(), String> {
        Ok(())
    }

    fn introduce(&mut self, _: [(Identity, &str); 2]) -> Result<(), String> {
        Ok(())
    }

    fn meet(
        &mut self,
        _: Identity,
        _: &Suggestion,
        _: Names<'_>,
    ) -> Result<Option<Identity>, String> {
        Ok(None)
    }

    fn ignore(&mut self, _: Identity, _: &Suggestion) {}

    fn set_receipts(&mut self, _: Identity, _: bool) -> Result<(), String> {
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
