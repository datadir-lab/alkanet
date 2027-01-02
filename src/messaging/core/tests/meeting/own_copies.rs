// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What we send on one device shows on our others, as sent by us (spec about several devices, section 5):
//! pictures, recordings, answers, forwarded, view-once and disappearing messages. Ana has a phone and a laptop,
//! Ben one device. Nobody else learns of the copies: the laptop sends Ben no receipt for them.

use crate::people::*;
use crate::syncing::{World, once};
use alkanet_envelope_core::{Body, Envelope, EventId, Life, MAX_PIECE, Media};
use alkanet_messaging_core::{CommandError, Message, Origin, State};

const DAY: u64 = 24 * 3_600_000;

/// Every envelope twice, the last first.
pub fn repeat_and_turn(envelopes: Vec<Envelope>) -> Vec<Envelope> {
    let mut twice = envelopes.clone();
    twice.extend(envelopes);
    twice.reverse();
    twice
}

/// In order, repeated, and reordered.
pub const RELAYS: [fn(Vec<Envelope>) -> Vec<Envelope>; 2] = [once, repeat_and_turn];

/// Lets envelopes travel between all three devices, and returns what the laptop sent.
pub fn travel(world: &mut World, relay: fn(Vec<Envelope>) -> Vec<Envelope>) -> Vec<Envelope> {
    let (mut pool, mut from_laptop) = (Vec::new(), Vec::new());
    for _ in 0..8 {
        let arriving = relay(core::mem::take(&mut pool));
        pool.extend(world.ana.exchange(arriving.clone()));
        let sent = world.laptop.exchange(arriving.clone());
        from_laptop.extend(sent.clone());
        pool.extend(sent);
        pool.extend(world.ben.exchange(arriving));
    }
    from_laptop
}

/// The message with this ID in the chat between Ana and Ben, which is there once.
pub fn shown(someone: &Someone, id: EventId) -> &Message {
    let with = if someone.client.me() == BEN { ANA } else { BEN };
    let messages = someone.client.contacts()[&with].messages.iter();
    let mut found = messages.filter(|message| message.id == id);
    let message = found.next().expect("it is shown");
    assert!(found.next().is_none(), "it is shown once");
    message
}

/// Nothing that the laptop sent says to Ben that something arrived.
fn assert_no_receipt(sent: &[Envelope]) {
    let is_receipt = |envelope: &&Envelope| matches!(body(envelope), Body::Delivered(_));
    assert_eq!(
        sent.iter().filter(is_receipt).count(),
        0,
        "own copies never send the contact a receipt"
    );
}

/// Whether these bytes are in anything that is saved, the pieces in the store included.
fn is_saved(who: &mut Someone, what: &[u8]) -> bool {
    who.keep_pieces();
    let disk = who.client.everything().expect("it can be saved");
    let mut records = disk.values().chain(who.pieces.values());
    records.any(|one| one.windows(what.len()).any(|part| part == what))
}

fn picture(pieces: usize) -> Vec<u8> {
    (0..MAX_PIECE * pieces - 7)
        .map(|at| u8::try_from(at % 251).expect("it is small"))
        .collect()
}

fn attach(world: &mut World, media: Media, bytes: &[u8]) -> EventId {
    let sent = world
        .ana
        .act(|client, moment| client.attach(BEN, media, bytes, moment));
    sent.expect("it is small enough")
}

#[test]
fn pictures_and_recordings_show_on_the_other_device_without_receipts() {
    for relay in RELAYS {
        let mut world = World::new();
        let (photo, voice) = (picture(3), picture(1));
        let photo_id = attach(&mut world, Media::Picture, &photo);
        let voice_id = attach(&mut world, Media::Voice, &voice);
        let sent = travel(&mut world, relay);
        assert_no_receipt(&sent);
        for (id, bytes) in [(photo_id, &photo), (voice_id, &voice)] {
            let copy = shown(&world.laptop, id);
            assert!(copy.is_ours(), "as sent by Ana");
            // Ben's receipts reach every device of Ana.
            assert!(matches!(copy.state, State::Sent | State::Delivered));
            assert!(
                copy.attachment
                    .as_ref()
                    .is_some_and(alkanet_messaging_core::Attachment::is_whole)
            );
            assert_eq!(world.laptop.bytes(BEN, id).as_ref(), Some(bytes));
            assert_eq!(world.ben.bytes(ANA, id).as_ref(), Some(bytes));
        }
        let kept = |someone: &mut Someone| {
            someone.keep_pieces();
            someone.pieces.values().map(Vec::len).sum::<usize>()
        };
        assert_eq!(kept(&mut world.laptop), kept(&mut world.ana));
    }
}

#[test]
fn a_restart_in_the_middle_of_a_picture_loses_nothing() {
    let mut world = World::new();
    let bytes = picture(3);
    let id = attach(&mut world, Media::Picture, &bytes);
    let sent = world.ana.exchange(Vec::new());
    let (first, rest) = sent.split_at(1);
    world.laptop.exchange(first.to_vec());
    world.laptop.restart(|_| ());
    world.laptop.exchange(sent.clone());
    world.laptop.exchange(rest.to_vec());
    assert_eq!(world.laptop.bytes(BEN, id), Some(bytes));
    assert!(shown(&world.laptop, id).is_ours());
}

#[test]
fn an_answer_shows_as_ours_also_without_the_message_it_answers() {
    for relay in RELAYS {
        let mut world = World::new();
        let asked = world.ben.write(ANA, "tea?").expect("Ana is known");
        travel(&mut world, relay);
        let said = world
            .ana
            .act(|client, moment| client.reply(BEN, asked, "yes", moment));
        let said = said.expect("it works");
        // The laptop deleted the question, so it does not have it.
        world
            .laptop
            .client
            .delete_message(BEN, asked)
            .expect("it is there");
        let other = world
            .ana
            .act(|client, moment| client.reply(BEN, asked, "no", moment));
        let other = other.expect("it works");
        assert_no_receipt(&travel(&mut world, relay));
        for (id, text) in [(said, "yes"), (other, "no")] {
            let copy = shown(&world.laptop, id);
            assert!(copy.is_ours());
            assert_eq!(
                (copy.text.as_str(), copy.notes.answers),
                (text, Some(asked))
            );
        }
    }
}

#[test]
fn forwarded_texts_and_pictures_show_as_forwarded() {
    for relay in RELAYS {
        let mut world = World::new();
        let text = world.ben.write(ANA, "news").expect("Ana is known");
        let bytes = picture(1);
        let photo = world
            .ben
            .act(|client, moment| client.attach(ANA, Media::Picture, &bytes, moment));
        let photo = photo.expect("it is small enough");
        travel(&mut world, relay);
        let forward = |ana: &mut Someone, of, bytes: Option<&[u8]>| {
            let done = ana.act(|client, moment| client.forward((BEN, of), &[BEN], bytes, moment));
            done.expect("it can be forwarded");
        };
        forward(&mut world.ana, text, None);
        forward(&mut world.ana, photo, Some(&bytes));
        travel(&mut world, relay);
        let ours = world.laptop.client.contacts()[&BEN].messages.iter();
        let ours: Vec<&Message> = ours.filter(|message| message.is_ours()).collect();
        assert_eq!(ours.len(), 2, "each shows once");
        assert!(
            ours.iter()
                .all(|message| message.notes.origin == Origin::Forwarded)
        );
        let (texts, pictures): (Vec<&Message>, _) = ours
            .into_iter()
            .partition(|message| message.attachment.is_none());
        assert_eq!(texts[0].text, "news");
        assert!(
            pictures[0]
                .attachment
                .as_ref()
                .is_some_and(alkanet_messaging_core::Attachment::is_whole)
        );
    }
}

#[test]
fn a_view_once_picture_leaves_no_bytes_on_the_other_device() {
    for relay in RELAYS {
        let mut world = World::new();
        let bytes = [0x5A; 700];
        let sent = world
            .ana
            .act(|client, moment| client.attach_once(BEN, Media::Picture, &bytes, moment));
        let id = sent.expect("it is small enough");
        assert_no_receipt(&travel(&mut world, relay));
        let copy = shown(&world.laptop, id).clone();
        let mine = shown(&world.ana, id);
        assert!(
            copy.is_ours() && copy.notes.is_once,
            "marked once, as on the phone"
        );
        assert_eq!(
            copy.attachment, mine.attachment,
            "a placeholder without bytes"
        );
        assert!(!is_saved(&mut world.laptop, &bytes), "T184: no bytes saved");
        world.laptop.restart(|_| ());
        assert!(!is_saved(&mut world.laptop, &bytes));
        assert_eq!(world.laptop.bytes(BEN, id), None);
        let opened = world.laptop.client.open_once(BEN, id);
        assert_eq!(opened.map(|_| ()), Err(CommandError::NotPossible));
        assert_eq!(
            world.ana.client.open_once(BEN, id).map(|_| ()),
            Err(CommandError::NotPossible)
        );
    }
}

fn brief(world: &mut World, life: Life) -> EventId {
    world
        .ana
        .act(|client, moment| client.set_life(BEN, Some(life), moment))
        .expect("it works");
    world.ana.write(BEN, "soon gone").expect("Ben is known")
}

#[test]
fn a_disappearing_message_ends_on_the_other_device_when_it_ends_here() {
    for relay in RELAYS {
        let mut world = World::new();
        let id = brief(&mut world, Life::Week);
        let sent = world.ana.exchange(Vec::new());
        // Both clocks agree, so that only the rule is measured, not the test bed's clocks.
        world.laptop.now = world.ana.now;
        world.laptop.exchange(relay(sent));
        let (here, there) = (
            shown(&world.ana, id).notes.ends_at,
            shown(&world.laptop, id).notes.ends_at,
        );
        assert!(there != 0 && there <= here, "never later than on the phone");
        assert!(here - there < 1_000, "within a second of the phone");
        let end = there;
        world.laptop.now = end;
        world.laptop.exchange(Vec::new());
        let left = world.laptop.client.contacts()[&BEN].visible(world.laptop.now);
        assert!(
            left.map(|message| message.id).all(|shown| shown != id),
            "T184: it ended"
        );
    }
}

#[test]
fn a_disappearing_message_that_ended_while_the_device_was_away_is_never_shown() {
    let mut world = World::new();
    let id = brief(&mut world, Life::Day);
    let sent = world.ana.exchange(Vec::new());
    world.laptop.now += 3 * DAY;
    world.laptop.exchange(sent);
    let messages = world.laptop.client.contacts()[&BEN].messages.iter();
    assert!(
        messages.map(|message| message.id).all(|one| one != id),
        "T184: never shown"
    );
}

#[test]
fn a_fast_clock_on_the_phone_gives_no_more_time() {
    let mut world = World::new();
    world.ana.now += 5 * DAY;
    let id = brief(&mut world, Life::Week);
    let sent = world.ana.exchange(Vec::new());
    world.laptop.exchange(sent);
    let there = shown(&world.laptop, id).notes.ends_at;
    assert!(
        there <= world.laptop.now + Life::Week.milliseconds(),
        "at most the life after it arrived"
    );
}
