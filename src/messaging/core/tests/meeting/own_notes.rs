// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What we say about messages on one device holds on our others (spec about several devices, section 5):
//! reactions, changes, taking back and the chat timer. Of two that our devices said while apart, every device keeps
//! the later one, the same one Ben keeps. What arrives before its message waits for it.

use crate::own_copies::{RELAYS, shown, travel};
use crate::people::*;
use crate::syncing::World;
use alkanet_envelope_core::{About, Between, Body, Envelope, EventId, Life, Media};

pub fn react(someone: &mut Someone, of: EventId, sign: &str) {
    let with = if someone.client.me() == BEN { ANA } else { BEN };
    let done = someone.act(|client, moment| client.react(with, of, sign, moment));
    done.expect("it works");
}

#[test]
fn a_reaction_and_taking_it_back_show_on_the_other_device() {
    for relay in RELAYS {
        let mut world = World::new();
        let theirs = world.ben.write(ANA, "tea?").expect("Ana is known");
        travel(&mut world, relay);
        react(&mut world.ben, theirs, "👍");
        react(&mut world.ana, theirs, "❤️");
        travel(&mut world, relay);
        let notes = &shown(&world.laptop, theirs).notes;
        assert_eq!((notes.ours.as_str(), notes.theirs.as_str()), ("❤️", "👍"));
        react(&mut world.ana, theirs, "");
        travel(&mut world, relay);
        assert_eq!(shown(&world.laptop, theirs).notes.ours, "");
    }
}

#[test]
fn of_two_reactions_from_own_devices_every_device_keeps_the_later_one() {
    for relay in RELAYS {
        let mut world = World::new();
        let theirs = world.ben.write(ANA, "tea?").expect("Ana is known");
        travel(&mut world, relay);
        world.laptop.now = world.ana.now + 1_000;
        react(&mut world.laptop, theirs, "😮");
        react(&mut world.ana, theirs, "❤️");
        travel(&mut world, relay);
        for device in [&world.ana, &world.laptop] {
            assert_eq!(shown(device, theirs).notes.ours, "😮", "the later one");
        }
        assert_eq!(
            shown(&world.ben, theirs).notes.theirs,
            "😮",
            "the same on Ben's device"
        );
    }
}

#[test]
fn a_change_of_our_text_shows_on_the_other_device_and_a_late_one_undoes_nothing() {
    for (turned, relay) in RELAYS.into_iter().enumerate() {
        let mut world = World::new();
        let id = world.ana.write(BEN, "helo").expect("Ben is known");
        for text in ["hello", "hello!"] {
            world.ana.now += 1_000;
            let done = world
                .ana
                .act(|client, moment| client.change(BEN, id, text, moment));
            done.expect("it can be changed");
        }
        travel(&mut world, relay);
        assert_eq!(shown(&world.laptop, id).text, "hello!");
        if turned == 0 {
            // A contact drops a change that arrives before its message. Only our own devices keep it.
            assert_eq!(shown(&world.ben, id).text, "hello!");
        }
    }
}

/// What Ana's phone sends after it wrote to Ben, and after it took that back.
fn written_and_taken_back(world: &mut World) -> (EventId, Vec<Envelope>, Vec<Envelope>) {
    let id = world.ana.write(BEN, "oops").expect("Ben is known");
    let written = world.ana.exchange(Vec::new());
    let done = world
        .ana
        .act(|client, moment| client.take_back(BEN, id, moment));
    done.expect("it is ours");
    (id, written, world.ana.exchange(Vec::new()))
}

#[test]
fn taking_back_erases_the_message_on_the_other_device() {
    let mut world = World::new();
    let (id, written, taken) = written_and_taken_back(&mut world);
    world.laptop.exchange(written);
    assert_eq!(shown(&world.laptop, id).text, "oops");
    world.laptop.exchange(taken);
    let left = shown(&world.laptop, id);
    assert!(left.notes.is_gone && left.text.is_empty());
}

#[test]
fn a_picture_taken_back_before_it_arrives_is_never_shown() {
    let mut world = World::new();
    let bytes = [0x33; 3_000];
    let id = world
        .ana
        .act(|client, moment| client.attach(BEN, Media::Picture, &bytes, moment));
    let id = id.expect("it is small enough");
    let written = world.ana.exchange(Vec::new());
    world
        .ana
        .act(|client, moment| client.take_back(BEN, id, moment))
        .expect("it is ours");
    let taken = world.ana.exchange(Vec::new());
    world.laptop.exchange(taken);
    world.laptop.restart(|_| ());
    world.laptop.exchange(written);
    let messages = world.laptop.client.contacts()[&BEN].messages.iter();
    assert!(
        messages
            .filter(|message| message.id == id)
            .all(|message| message.notes.is_gone)
    );
    assert_eq!(world.laptop.bytes(BEN, id), None, "nothing of it is left");
}

#[test]
fn a_text_taken_back_before_it_arrives_is_never_shown() {
    let mut world = World::new();
    let (id, written, taken) = written_and_taken_back(&mut world);
    world.laptop.exchange(taken);
    world.laptop.exchange(written);
    let messages = world.laptop.client.contacts()[&BEN].messages.iter();
    assert!(
        messages
            .filter(|message| message.id == id)
            .all(|message| message.notes.is_gone)
    );
}

#[test]
fn a_reaction_that_arrives_before_its_message_waits_for_it_also_after_a_restart() {
    let mut world = World::new();
    let theirs = world.ben.write(ANA, "tea?").expect("Ana is known");
    let from_ben = world.ben.exchange(Vec::new());
    world.ana.exchange(from_ben.clone());
    react(&mut world.ana, theirs, "❤️");
    let mut notes = world.ana.exchange(Vec::new());
    let mine = world.ana.write(BEN, "yes").expect("Ben is known");
    let written = world.ana.exchange(Vec::new());
    let done = world
        .ana
        .act(|client, moment| client.change(BEN, mine, "yes!", moment));
    done.expect("it can be changed");
    notes.extend(world.ana.exchange(Vec::new()));
    world.laptop.exchange(notes);
    world.laptop.restart(|_| ());
    world.laptop.exchange(from_ben);
    world.laptop.exchange(written);
    assert_eq!(shown(&world.laptop, theirs).notes.ours, "❤️");
    assert_eq!(shown(&world.laptop, mine).text, "yes!");
}

#[test]
fn a_copy_never_changes_what_the_contact_said() {
    let mut world = World::new();
    let theirs = world.ben.write(ANA, "tea?").expect("Ana is known");
    travel(&mut world, RELAYS[0]);
    react(&mut world.ben, theirs, "👍");
    travel(&mut world, RELAYS[0]);
    react(&mut world.ana, theirs, "❤️");
    let done = world
        .ana
        .act(|client, moment| client.take_back(BEN, theirs, moment));
    assert!(done.is_err(), "not ours");
    travel(&mut world, RELAYS[0]);
    let notes = &shown(&world.laptop, theirs).notes;
    assert_eq!((notes.ours.as_str(), notes.theirs.as_str()), ("❤️", "👍"));
    assert_eq!(shown(&world.laptop, theirs).text, "tea?");
}

fn life(someone: &Someone) -> (Option<Life>, Option<Life>) {
    let wishes = someone.client.contacts()[&BEN].wishes;
    (wishes.ours, wishes.theirs)
}

#[test]
fn the_timer_of_one_device_holds_on_the_other_and_the_later_one_wins() {
    for relay in RELAYS {
        let mut world = World::new();
        let set = |someone: &mut Someone, to| {
            let done = someone.act(|client, moment| client.set_life(BEN, to, moment));
            done.expect("it works");
        };
        set(&mut world.ana, Some(Life::Week));
        travel(&mut world, relay);
        assert_eq!(
            life(&world.laptop),
            (Some(Life::Week), None),
            "ours, not theirs"
        );
        world.laptop.now = world.ana.now + 1_000;
        set(&mut world.laptop, Some(Life::Day));
        set(&mut world.ana, Some(Life::Quarter));
        travel(&mut world, relay);
        assert_eq!(life(&world.ana), (Some(Life::Day), None));
        assert_eq!(life(&world.laptop), (Some(Life::Day), None));
        assert_eq!(
            world.ben.client.contacts()[&ANA].wishes.theirs,
            Some(Life::Day)
        );
        world.laptop.restart(|_| ());
        let new = world.laptop.write(BEN, "brief").expect("Ben is known");
        assert_ne!(
            shown(&world.laptop, new).notes.ends_at,
            0,
            "new messages use it"
        );
    }
}

#[test]
fn a_copy_that_takes_back_or_changes_a_message_of_ben_is_ignored() {
    let mut world = World::new();
    let theirs = world.ben.write(ANA, "tea?").expect("Ana is known");
    travel(&mut world, RELAYS[0]);
    let is_copy = |envelope: &&Envelope| matches!(body(envelope), Body::Between(between) if matches!(*between, Between::OwnCopy { .. }));
    for what in [
        About::TakenBack,
        About::Change("coffee?".to_owned()),
        About::Reaction("👀".to_owned()),
    ] {
        // Each forged copy needs an event ID of its own.
        world.ana.write(BEN, "anything").expect("Ben is known");
        let sent = world.ana.exchange(Vec::new());
        let copy = sent.iter().find(is_copy).expect("the laptop gets a copy");
        let about = Body::About { of: theirs, what };
        let between = Between::OwnCopy {
            chat: BEN.0,
            body: Box::new(about),
        };
        let forged = forge(copy, ANA, copy, Body::Between(Box::new(between)));
        world.laptop.exchange(vec![forged]);
    }
    let left = shown(&world.laptop, theirs);
    assert!(
        !left.notes.is_gone,
        "only our own messages can be taken back"
    );
    assert_eq!(left.text, "tea?");
    assert_eq!(left.notes.ours, "👀", "the forged copies did arrive");
}
