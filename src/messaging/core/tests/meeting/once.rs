// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Pictures and recordings that can be opened once. See ADR-0046.

use crate::people::{ANA, BEN, Someone, ana_and_ben, body, forge};
use alkanet_crypto_core::Identity;
use alkanet_envelope_core::{Body, EventId, Life, MAX_PIECE, Media};
use alkanet_messaging_core::{CommandError, Message, State};

const DAY: u64 = 24 * 3_600_000;

fn message(of: &Someone, with: Identity) -> &Message {
    let chat = &of.client.contacts()[&with];
    chat.messages.last().expect("there is one")
}

/// Whether these bytes are in anything that is saved, the pieces in the store included.
fn is_saved(who: &mut Someone, what: &[u8]) -> bool {
    who.keep_pieces();
    let disk = who.client.everything().expect("it can be saved");
    let mut records = disk.values().chain(who.pieces.values());
    records.any(|one| one.windows(what.len()).any(|part| part == what))
}

/// Ana sends one with these bytes, and it arrives.
fn sent(bytes: &[u8]) -> (Someone, Someone, EventId) {
    let (mut ana, mut ben) = ana_and_ben();
    let id = ana.act(|client, moment| client.attach_once(BEN, Media::Picture, bytes, moment));
    let id = id.expect("it is small enough");
    let events = ana.exchange(Vec::new());
    ben.exchange(events);
    (ana, ben, id)
}

#[test]
fn it_opens_once_and_never_again() {
    let (_, mut ben, id) = sent(&[77; 9]);
    assert!(message(&ben, ANA).opens_once());
    ben.restart(|_| ());
    assert!(message(&ben, ANA).opens_once(), "it was not opened yet");
    let mut disk = ben.client.everything().unwrap();
    ben.client.saved();
    ben.client.open_once(ANA, id).unwrap();
    // Erased at the moment when it is handed out, and not when someone has finished looking.
    ben.client.changes().unwrap().apply(&mut disk);
    assert_eq!(disk, ben.client.everything().unwrap());
    assert!(!is_saved(&mut ben, &[77; 9]));
    for _ in 0..2 {
        assert_eq!(
            ben.client.open_once(ANA, id),
            Err(CommandError::NotPossible)
        );
        let left = message(&ben, ANA);
        assert!(left.notes.is_gone && left.notes.is_once && left.attachment.is_none());
        ben.restart(|_| ());
    }
}

/// The app reads it before it is erased, and the store has nothing of it after a save. See ADR-0057.
#[test]
fn nothing_of_it_is_in_the_store_after_it_is_opened() {
    let (_, mut ben, id) = sent(&[77; 9]);
    ben.restart(|_| ());
    assert!(!ben.pieces.is_empty());
    assert_eq!(ben.bytes(ANA, id), Some(vec![77; 9]), "read first");
    ben.client.open_once(ANA, id).unwrap();
    assert_eq!(ben.bytes(ANA, id), None);
    ben.keep_pieces();
    ben.client.saved();
    assert!(
        ben.pieces.is_empty(),
        "the store has nothing of it after a save"
    );
}

/// Otherwise it would lie on the device of its author for ever.
#[test]
fn its_author_keeps_no_copy() {
    let (mut ana, _) = ana_and_ben();
    ana.act(|client, moment| client.attach_once(BEN, Media::Voice, &[78; 9], moment))
        .unwrap();
    let ours = message(&ana, BEN).clone();
    assert_eq!(ours.attachment.as_ref().unwrap().arrived(), 0);
    assert_eq!(ours.attachment.unwrap().media(), Media::Voice);
    ana.exchange(Vec::new());
    assert!(!is_saved(&mut ana, &[78; 9]));
    ana.restart(|_| ());
    assert_eq!(message(&ana, BEN).state, State::Sent);
    let refused = ana.client.open_once(BEN, ours.id);
    assert_eq!(refused, Err(CommandError::NotPossible));
}

/// When someone looks at something is their own business.
#[test]
fn nobody_is_told_that_it_was_opened() {
    let (_, mut ben, id) = sent(&[77; 9]);
    // The receipt says that it arrived.
    ben.exchange(Vec::new());
    ben.client.open_once(ANA, id).unwrap();
    ben.now += DAY;
    assert_eq!(ben.exchange(Vec::new()), []);
}

#[test]
fn half_a_picture_is_not_used_up() {
    let (mut ana, mut ben) = ana_and_ben();
    let picture = vec![5; MAX_PIECE + 1];
    let id = ana.act(|client, moment| client.attach_once(BEN, Media::Picture, &picture, moment));
    let id = id.unwrap();
    let mut events = ana.exchange(Vec::new());
    let last = events.pop().unwrap();
    ben.exchange(events);
    assert_eq!(
        ben.client.open_once(ANA, id),
        Err(CommandError::NotPossible)
    );
    ben.exchange(vec![last]);
    assert_eq!(ben.bytes(ANA, id), Some(picture));
    ben.client.open_once(ANA, id).unwrap();
}

/// An attack: send the pieces again, to fill the place of what was opened.
#[test]
fn it_does_not_come_back() {
    let (mut ana, mut ben, id) = sent(&[77; 9]);
    ben.client.open_once(ANA, id).unwrap();
    ana.write(BEN, "x").unwrap();
    let events = ana.exchange(Vec::new());
    let piece = Body::Piece {
        media: Media::Picture,
        of: id,
        part: 0,
        parts: 1,
        bytes: vec![1],
    };
    let again = forge(&events[0], ANA, &events[0], piece);
    ben.exchange(vec![again]);
    let left = message(&ben, ANA);
    assert!(left.notes.is_gone && left.attachment.is_none());
}

/// An attack: say that a picture of ours opens once, so that we lose it.
#[test]
fn nobody_can_limit_what_we_sent() {
    let (mut ana, mut ben) = ana_and_ben();
    let ours = ana.act(|client, moment| client.attach(BEN, Media::Picture, &[4; 9], moment));
    let ours = ours.unwrap();
    let events = ana.exchange(Vec::new());
    ben.exchange(events);
    ben.write(ANA, "x").unwrap();
    let events = ben.exchange(Vec::new());
    let last = events.last().unwrap();
    let piece = Body::Piece {
        media: Media::Picture,
        of: ours,
        part: 0,
        parts: 1,
        bytes: vec![1],
    };
    let forged = forge(last, BEN, last, Body::Once(Box::new(piece)));
    ana.exchange(vec![forged]);
    let mut messages = ana.client.contacts()[&BEN].messages.iter();
    let kept = messages.find(|message| message.id == ours).unwrap();
    assert!(!kept.notes.is_once);
    assert!(kept.attachment.is_some());
    assert_eq!(ana.bytes(BEN, ours), Some(vec![4; 9]));
}

#[test]
fn it_also_disappears_after_the_time_of_the_chat() {
    let (mut ana, mut ben) = ana_and_ben();
    ana.act(|client, moment| client.set_life(BEN, Some(Life::Day), moment))
        .unwrap();
    let send = |ana: &mut Someone| {
        let id = ana.act(|client, moment| client.attach_once(BEN, Media::Picture, &[6; 9], moment));
        id.unwrap()
    };
    let opened = send(&mut ana);
    send(&mut ana);
    let events = ana.exchange(Vec::new());
    let is_both =
        |one: &_| matches!(body(one), Body::Brief { body, .. } if matches!(*body, Body::Once(_)));
    assert_eq!(events.iter().filter(|one| is_both(one)).count(), 2);
    ben.exchange(events);
    ben.client.open_once(ANA, opened).unwrap();
    let count = |ben: &Someone| ben.client.contacts()[&ANA].visible(ben.now).count();
    assert_eq!(count(&ben), 2);
    ben.now += DAY;
    ben.exchange(Vec::new());
    assert_eq!(count(&ben), 0, "nothing says that there was one");
    let chat = &ben.client.contacts()[&ANA];
    assert!(chat.messages.iter().all(|message| message.at == 0));
    assert!(!is_saved(&mut ben, &[6; 9]));
}
