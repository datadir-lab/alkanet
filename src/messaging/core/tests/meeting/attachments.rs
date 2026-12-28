// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Pictures and recordings travel inside the chat, in several events. See ADR-0040.

use crate::people::*;
use alkanet_crypto_core::Identity;
use alkanet_envelope_core::{Body, Envelope, EventId, MAX_PIECE, Media};
use alkanet_messaging_core::{CommandError, MAX_ATTACHMENT, Message, State};
use alkanet_relays_core::{Refusal, Response};
use alkanet_routes_core::Mode::Fast;

/// Needs three events.
fn sample() -> Vec<u8> {
    let bytes = (0..MAX_PIECE * 2 + 5).map(|at| u8::try_from(at % 251).expect("it is small"));
    bytes.collect()
}

fn send(someone: &mut Someone, to: Identity, picture: &[u8]) -> Result<EventId, CommandError> {
    someone.act(|client, moment| client.attach(to, Media::Picture, picture, moment))
}

fn last(someone: &Someone, with: Identity) -> &Message {
    let chat = &someone.client.contacts()[&with];
    chat.messages.last().expect("there is a message")
}

fn shown(someone: &Someone, with: Identity) -> Option<Vec<u8>> {
    last(someone, with).attachment.as_ref()?.bytes()
}

/// A picture on the way from Ana to Ben.
fn on_the_way(ana: &mut Someone) -> Vec<Envelope> {
    send(ana, BEN, &sample()).expect("it is small enough");
    let sent = ana.exchange(Vec::new());
    assert_eq!(sent.len(), 3);
    sent
}

fn piece(picture: u8, part: u8, parts: u8) -> Body {
    Body::Piece {
        media: Media::Picture,
        of: EventId([picture; 16]),
        part,
        parts,
        bytes: vec![part; 3],
    }
}

#[test]
fn a_picture_arrives_whole_and_is_confirmed_once() {
    let (mut ana, mut ben) = ana_and_ben();
    let sent = on_the_way(&mut ana);
    assert_eq!(last(&ana, BEN).state, State::Sent);
    let answers = ben.exchange(sent);
    assert_eq!(shown(&ben, ANA), Some(sample()));
    assert_eq!(ben.client.contacts()[&ANA].messages.len(), 1);
    assert_eq!(ben.client.contacts()[&ANA].unread(), 1);
    assert_eq!(answers.len(), 1, "one receipt for all of it");
    ana.exchange(answers);
    assert_eq!(last(&ana, BEN).state, State::Delivered);
    assert_eq!(shown(&ana, BEN), Some(sample()), "we see it too");
}

#[test]
fn pieces_may_come_in_any_order_twice_and_after_a_restart() {
    let (mut ana, mut ben) = ana_and_ben();
    let mut sent = on_the_way(&mut ana);
    sent.reverse();
    let rest = sent.split_off(1);
    assert_eq!(ben.exchange(sent.clone()), [], "no receipt for a part");
    let picture = last(&ben, ANA).attachment.clone().unwrap();
    assert_eq!((picture.arrived(), picture.parts()), (1, 3));
    assert_eq!(picture.bytes(), None);
    ben.restart(|_| ());
    ben.exchange([sent, rest].concat());
    assert_eq!(shown(&ben, ANA), Some(sample()));
    ben.restart(|_| ());
    assert_eq!(shown(&ben, ANA), Some(sample()));
    assert_eq!(ben.client.contacts()[&ANA].messages.len(), 1);
}

#[test]
fn sending_continues_after_a_restart_where_it_stopped() {
    let (mut ana, mut ben) = ana_and_ben();
    send(&mut ana, BEN, &sample()).unwrap();
    let mut sent = ana.exchange_at_once(Vec::new());
    assert!(sent.len() < 3);
    assert_eq!(last(&ana, BEN).state, State::Waiting);
    ana.restart(|_| ());
    sent.extend(ana.exchange(Vec::new()));
    assert_eq!(sent.len(), 3, "nothing is sent twice");
    assert_eq!(last(&ana, BEN).state, State::Sent);
    ben.exchange(sent);
    assert_eq!(shown(&ben, ANA), Some(sample()));
}

/// Otherwise it would look sent, and the other person waits for ever.
#[test]
fn a_picture_fails_as_a_whole() {
    let (mut ana, _) = ana_and_ben();
    send(&mut ana, BEN, &sample()).unwrap();
    ana.now += 60_000;
    let refused = Response::Refused(Refusal::Expired);
    for request in ana.act(|client, moment| client.due(moment, &[Fast])) {
        let answer = crate::plain::answer(&request.bytes, &refused);
        ana.act(|client, moment| client.answer(request.id, Some(&answer), moment));
    }
    assert_eq!(last(&ana, BEN).state, State::Failed);
    assert_eq!(ana.exchange(Vec::new()), [], "the rest is not sent");
    ana.restart(|_| ());
    assert_eq!(last(&ana, BEN).state, State::Failed);
}

#[test]
fn pictures_have_a_limit_and_nothing_is_sent_beyond_it() {
    let (mut ana, _) = ana_and_ben();
    for picture in [vec![1; MAX_ATTACHMENT + 1], Vec::new()] {
        assert_eq!(send(&mut ana, BEN, &picture), Err(CommandError::TooLong));
    }
    assert_eq!(send(&mut ana, EVE, &[1]), Err(CommandError::UnknownContact));
    assert_eq!(ana.exchange(Vec::new()), []);
    assert!(send(&mut ana, BEN, &vec![1; MAX_ATTACHMENT]).is_ok());
}

/// An attack: change what was already shown, or fill the chat with contradictions.
#[test]
fn a_picture_cannot_be_exchanged_piece_by_piece() {
    let (mut ana, mut ben) = ana_and_ben();
    for body in [piece(7, 0, 2), piece(7, 1, 2)] {
        let sent = from_ana(&mut ana, body);
        ben.exchange(vec![sent]);
    }
    let before = shown(&ben, ANA);
    assert_eq!(before, Some(vec![0, 0, 0, 1, 1, 1]));
    let other = Body::Piece {
        media: Media::Picture,
        of: EventId([7; 16]),
        part: 0,
        parts: 2,
        bytes: vec![9; 3],
    };
    for body in [other, piece(7, 2, 3)] {
        let sent = from_ana(&mut ana, body);
        ben.exchange(vec![sent]);
    }
    assert_eq!(shown(&ben, ANA), before);
    assert_eq!(ben.client.contacts()[&ANA].messages.len(), 1);
    assert_eq!(ben.client.contacts()[&ANA].unreadable, 2);
}

/// An attack: turn a message, even one of ours, into a picture.
#[test]
fn a_picture_cannot_take_the_place_of_a_message() {
    let (mut ana, mut ben) = ana_and_ben();
    let ours = ben.write(ANA, "mine").unwrap();
    ben.exchange(Vec::new());
    ana.write(BEN, "hers").unwrap();
    ben.exchange(ana.exchange(Vec::new()));
    let hers = last(&ben, ANA).id;
    for id in [ours, hers] {
        let body = Body::Piece {
            media: Media::Picture,
            of: id,
            part: 0,
            parts: 1,
            bytes: vec![1],
        };
        let sent = from_ana(&mut ana, body);
        ben.exchange(vec![sent]);
    }
    let messages = &ben.client.contacts()[&ANA].messages;
    let texts: Vec<_> = messages.iter().map(|message| &*message.text).collect();
    assert_eq!(texts, ["mine", "hers"]);
    assert!(messages.iter().all(|message| message.attachment.is_none()));
}

/// An attack: show something to a person who has not agreed to anything.
#[test]
fn strangers_cannot_send_pictures() {
    let (mut ana, mut eve) = (Someone::new(ANA), Someone::new(EVE));
    let invite = ana.invite();
    eve.accept(&invite).unwrap();
    let hello = eve.exchange(Vec::new());
    let picture = forge(&hello[0], EVE, &hello[0], piece(7, 0, 1));
    ana.exchange(vec![picture]);
    assert!(ana.client.contacts().is_empty());

    let mut ana = Someone::new(ANA);
    let invite = ana.invite();
    let mut eve = Someone::new(EVE);
    eve.accept(&invite).unwrap();
    let hello = eve.exchange(Vec::new());
    ana.exchange(hello.clone());
    let picture = forge(&hello[0], EVE, &hello[0], piece(7, 0, 1));
    ana.exchange(vec![picture]);
    assert_eq!(ana.client.contacts()[&EVE].messages, []);
    assert_eq!(send(&mut ana, EVE, &[1]), Err(CommandError::NotAllowed));
}

#[test]
fn a_recording_stays_a_recording() {
    let (mut ana, mut ben) = ana_and_ben();
    let sound = sample();
    ana.act(|client, moment| client.attach(BEN, Media::Voice, &sound, moment))
        .expect("it is small enough");
    ben.exchange(ana.exchange(Vec::new()));
    ana.restart(|_| ());
    ben.restart(|_| ());
    for (someone, with) in [(&ana, BEN), (&ben, ANA)] {
        let attachment = last(someone, with).attachment.as_ref().unwrap();
        assert_eq!(attachment.media(), Media::Voice);
        assert_eq!(attachment.bytes(), Some(sample()));
    }
}

/// An attack: let one decoder read what was meant for another.
#[test]
fn a_recording_cannot_become_a_picture() {
    let (mut ana, mut ben) = ana_and_ben();
    let of_voice = Body::Piece {
        media: Media::Voice,
        of: EventId([7; 16]),
        part: 0,
        parts: 2,
        bytes: vec![1],
    };
    for body in [of_voice, piece(7, 1, 2)] {
        let sent = from_ana(&mut ana, body);
        ben.exchange(vec![sent]);
    }
    let attachment = last(&ben, ANA).attachment.as_ref().unwrap();
    assert_eq!(
        (attachment.media(), attachment.arrived()),
        (Media::Voice, 1)
    );
    assert_eq!(ben.client.contacts()[&ANA].unreadable, 1);
}
