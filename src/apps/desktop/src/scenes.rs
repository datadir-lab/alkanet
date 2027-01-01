// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Screens with pretended people, for pictures: `--snap screen.png --scene chat`.

use crate::pretended::{Pretended, chat_id, suggested};
use crate::pretended_updates::Stage;
use alkanet_envelope_core::EventId;
use alkanet_messaging_core::Way;
use alkanet_messaging_ui::words::WORDS;
use alkanet_messaging_ui::{Backend, Change, Input, Panel, Purpose, Refusal, Screen, Start};
use rune::SecretInput;
use std::path::Path;

/// A name, and how to get from an empty screen to the scene.
type Scene = (&'static str, fn(&mut Screen));

pub const SCENES: &[Scene] = &[
    ("chat", chat),
    ("blocked", |screen| {
        chat(screen);
        screen.open = Some(chat_id(2));
    }),
    ("unconfirmed", |screen| {
        chat(screen);
        screen.open = Some(chat_id(3));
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
        screen.open = Some(chat_id(5));
    }),
    ("introduce", |screen| {
        chat(screen);
        screen.panel = Panel::Introduce;
    }),
    ("introduce-to", |screen| {
        chat(screen);
        screen.panel = Panel::IntroduceTo(chat_id(5));
        screen.first_name = rune::TextEdit::new("Ben from the garden");
        screen.tried = true;
    }),
    ("meet-first", |screen| meet(screen, "")),
    ("meet-second", |screen| meet(screen, "alkanet:pretended")),
    ("picture", |screen| {
        chat(screen);
        screen.panel = Panel::Picture(EventId([3; 16]));
    }),
    ("send-picture", |screen| {
        chat(screen);
        screen.prepare(chat_id(1), Path::new("garden.jpg"));
    }),
    ("once", |screen| {
        chat(screen);
        screen.open = Some(chat_id(5));
    }),
    ("send-once", |screen| {
        chat(screen);
        screen.prepare(chat_id(1), Path::new("garden.jpg"));
        screen.once.picture = true;
    }),
    ("forward", |screen| {
        chat(screen);
        screen.panel = Panel::Forward(EventId([2; 16]), vec![chat_id(5)]);
    }),
    ("share", |screen| {
        chat(screen);
        screen.sharing.is_open = true;
    }),
    ("share-place", |screen| {
        chat(screen);
        screen.panel = Panel::Place(chat_id(1));
        screen.sharing.position = rune::TextEdit::new("somewhere");
        screen.tried = true;
    }),
    ("place", |screen| {
        chat(screen);
        screen.open = Some(chat_id(3));
    }),
    ("menu", |screen| {
        chat(screen);
        screen.marked = Some(EventId([5; 16]));
    }),
    ("reply", |screen| {
        chat(screen);
        screen.purpose = Some(Purpose::Reply(EventId([2; 16])));
        screen.draft = rune::TextEdit::new("What time?");
    }),
    ("find", |screen| {
        chat(screen);
        screen.finding.is_open = true;
        screen.finding.text = rune::TextEdit::new("What time?");
        screen.found = Some(EventId([5; 16]));
    }),
    ("find-starred", |screen| {
        chat(screen);
        screen.finding.is_open = true;
        screen.finding.only_starred = true;
        screen.finding.within = Some(chat_id(1));
    }),
    ("away", |screen| {
        chat(screen);
        screen.panel = Panel::Away;
        screen.finding.in_archive = true;
    }),
    ("record", |screen| voice(screen, true)),
    ("recorded", |screen| voice(screen, false)),
    ("send-no-picture", |screen| {
        chat(screen);
        screen.prepare(chat_id(1), Path::new("notes.txt"));
    }),
    ("delete", |screen| {
        chat(screen);
        screen.panel = Panel::Delete;
    }),
    ("updates-nobody", |screen| {
        updates(screen, Stage::Nobody, Panel::Updates);
    }),
    ("updates-choose", |screen| {
        updates(screen, Stage::Choosing, Panel::Audience);
    }),
    ("updates-write", |screen| {
        updates(screen, Stage::Writing, Panel::Updates);
        screen.posting.text = rune::TextEdit::new("Picked the first beans too");
        screen.posting.has_picture = true;
    }),
    ("updates-received", |screen| {
        updates(screen, Stage::Received, Panel::Updates);
    }),
    ("updates-ours", |screen| {
        updates(screen, Stage::Ours, Panel::Updates);
    }),
    ("updates-later", |screen| {
        updates(screen, Stage::Later, Panel::Updates);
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
        screen.open = Some(chat_id(4));
        screen.revealed = screen.open;
    }),
    ("first", |screen| {
        *screen = pretended(true, true);
        let _ = screen.enter();
    }),
    ("asked", |screen| {
        chat(screen);
        screen.open = Some(chat_id(6));
    }),
    ("public-request", |screen| {
        chat(screen);
        screen.open = Some(chat_id(7));
    }),
    ("public", |screen| {
        chat(screen);
        screen.panel = Panel::Public;
    }),
    ("public-question", |screen| {
        *screen = pretended(true, true);
        let _ = screen.enter();
        screen.relay = rune::TextEdit::new("relay.example:4600");
        screen.panel = Panel::Public;
    }),
    ("replace", |screen| {
        chat(screen);
        screen.panel = Panel::Replace;
    }),
    ("give-up", |screen| {
        chat(screen);
        screen.panel = Panel::GiveUp;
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
    ("passphrase", |screen| changing(screen, None)),
    ("passphrase-wrong", |screen| {
        changing(screen, Some(Change::Wrong));
        screen.passphrase = SecretInput::new("pretended new");
        screen.repeated = SecretInput::new("pretended new");
    }),
    ("passphrase-keys", |screen| {
        changing(screen, Some(Change::Running(0, 0)));
    }),
    ("passphrase-changing", |screen| {
        changing(screen, Some(Change::Running(1_240, 3_100)));
    }),
    ("passphrase-done", |screen| {
        changing(screen, Some(Change::Done));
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
        Ok(Box::new(Pretended {
            is_alone,
            ..Pretended::default()
        }))
    });
    Screen::new(connect, locked, 12)
}

fn chat(screen: &mut Screen) {
    pretend(screen, true);
    let _ = screen.enter();
    screen.open = Some(chat_id(1));
    screen.refresh();
}

/// A recording for the first chat, which is still made or is being heard.
fn voice(screen: &mut Screen, is_recording: bool) {
    let connect = Box::new(move |_: &Start<'_>| -> Result<Box<dyn Backend>, Refusal> {
        Ok(Box::new(Pretended::with_voice(is_recording)))
    });
    *screen = Screen::new(connect, true, 12);
    let _ = screen.enter();
    screen.open = Some(chat_id(1));
    screen.refresh();
}

/// The Updates page, or the question who gets them.
fn updates(screen: &mut Screen, stage: Stage, panel: Panel) {
    let connect = Box::new(move |_: &Start<'_>| -> Result<Box<dyn Backend>, Refusal> {
        Ok(Box::new(Pretended {
            stage,
            ..Pretended::default()
        }))
    });
    *screen = Screen::new(connect, true, 12);
    let _ = screen.enter();
    screen.open = Some(chat_id(1));
    screen.panel = panel;
    screen.refresh();
}

/// The form for a new passphrase, and how the change goes.
fn changing(screen: &mut Screen, change: Option<Change>) {
    let wrong = change == Some(Change::Wrong);
    let connect = Box::new(move |_: &Start<'_>| -> Result<Box<dyn Backend>, Refusal> {
        let change = change.clone();
        Ok(Box::new(Pretended {
            change,
            ..Pretended::default()
        }))
    });
    *screen = Screen::new(connect, true, 12);
    let _ = screen.enter();
    screen.open = Some(chat_id(1));
    screen.panel = Panel::NewPassphrase;
    if wrong {
        // Before the refresh, which refuses what is in the field then.
        screen.current = SecretInput::new("pretended old");
    }
    screen.refresh();
}

fn meet(screen: &mut Screen, invite: &str) {
    chat(screen);
    screen.contact_name = rune::TextEdit::new("Lena from the choir");
    screen.own_name = rune::TextEdit::new("Ana");
    screen.panel = Panel::Meet(suggested(invite));
}
