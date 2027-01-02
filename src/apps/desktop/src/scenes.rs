// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Screens with pretended people, for pictures: `--snap screen.png --scene chat`.

use crate::call_scenes;
use crate::checking_scenes::{self as checking, practice};
use crate::pretended::{Pretended, chat_id, suggested};
use crate::scene_start::{chat, entered};
use crate::scenes_copied::{copied, copied_unblock};
use crate::scenes_keychain as keychain;
use crate::scenes_own_face as own_face;
use alkanet_envelope_core::EventId;
use alkanet_messaging_core::Way;
use alkanet_messaging_ui::words::WORDS;
use alkanet_messaging_ui::{Backend, Change, Panel, Purpose, Refusal, Screen, Start};
use rune::SecretInput;
use std::path::Path;

/// What someone types who got an invite from Ana: their name, the invite, Ana's name and a passphrase.
pub const INVITED: [&str; 4] = ["Ben", "alkanet:pretended", "Ana", "seven quiet lanterns"];

/// A name, and how to get from an empty screen to the scene.
pub type Scene = (&'static str, fn(&mut Screen));

pub const SCENES: &[Scene] = &[
    ("chat", chat),
    ("blocked", |screen| open(screen, 2)),
    ("news", |screen| open(screen, 5)),
    ("unblock", |screen| {
        chat(screen);
        screen.open = Some(chat_id(2));
        screen.panel = Panel::Unblock;
    }),
    ("copied", |screen| copied(screen, 2)),
    ("copied-unblock", copied_unblock),
    ("own-copied", |screen| copied(screen, 1)),
    ("unconfirmed", |screen| open(screen, 3)),
    ("how-to-check", |screen| {
        chat(screen);
        screen.panel = Panel::HowToCheck;
    }),
    ("practice-start", practice::start),
    ("practice-check", practice::check),
    ("practice-same", practice::same),
    ("practice-different", practice::different),
    ("check", |screen| checking::check(screen, Way::Call)),
    ("check-together", |screen| {
        checking::check(screen, Way::Together);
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
    ("me-no-picture", own_face::none),
    ("me-picture-trouble", own_face::trouble),
    ("about", |screen| {
        chat(screen);
        screen.own_name = rune::TextEdit::new("Ana");
        screen.panel = Panel::About;
    }),
    ("introduced", |screen| open(screen, 5)),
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
    ("once", |screen| open(screen, 5)),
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
    ("place", |screen| open(screen, 3)),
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
    ("new", |screen| pretend(screen, false)),
    ("new-tip", crate::start_scenes::tip),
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
    ("new-relay", crate::start_scenes::with_relay),
    ("new-invite", crate::start_scenes::invite),
    ("new-expired", crate::start_scenes::expired),
    ("locked", |screen| pretend(screen, true)),
    ("keychain-off", keychain::off),
    ("keychain-on", keychain::on),
    ("keychain-missing", keychain::missing),
    ("keychain-ask", keychain::ask),
    ("keychain-failed", keychain::failed),
    ("request", |screen| {
        chat(screen);
        screen.open = Some(chat_id(4));
        screen.revealed = screen.open;
    }),
    ("first", |screen| {
        *screen = pretended(true, true);
        let _ = screen.enter();
    }),
    ("asked", |screen| open(screen, 6)),
    ("public-request", |screen| open(screen, 7)),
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
    ("call-incoming", call_scenes::incoming),
    ("call-outgoing", call_scenes::outgoing),
    ("call-running", call_scenes::running),
    ("call-no-tor", call_scenes::no_tor),
    ("call-failed", call_scenes::failed),
    ("call-switch", call_scenes::switch),
    ("use-invite", |screen| {
        chat(screen);
        screen.own_name = rune::TextEdit::new("Ana");
        screen.panel = Panel::UseInvite;
        screen.tried = true;
    }),
];

pub fn pretend(screen: &mut Screen, locked: bool) {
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

/// Our own page, with what this backend pretends.
pub fn me_with(screen: &mut Screen, make: impl Fn() -> Pretended + 'static) {
    entered(screen, make);
    screen.name = rune::TextEdit::new("Ana");
    screen.panel = Panel::Me;
}

/// The chats, with this one open.
fn open(screen: &mut Screen, number: u8) {
    chat(screen);
    screen.open = Some(chat_id(number));
}

/// A recording for the first chat, which is still made or is being heard.
fn voice(screen: &mut Screen, is_recording: bool) {
    entered(screen, move || Pretended::with_voice(is_recording));
    screen.open = Some(chat_id(1));
    screen.refresh();
}

/// The form for a new passphrase, and how the change goes.
fn changing(screen: &mut Screen, change: Option<Change>) {
    let wrong = change == Some(Change::Wrong);
    let changes = move || Pretended {
        change: change.clone(),
        ..Pretended::default()
    };
    entered(screen, changes);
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
