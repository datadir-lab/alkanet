// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Answers, reactions, changes, and taking messages back. See ADR-0043.

use crate::people::*;
use alkanet_crypto_core::Identity;
use alkanet_envelope_core::{About, Body, EventId, Media};
use alkanet_messaging_core::{CHANGEABLE, CommandError, Message};

/// Both have a message from Ana and one from Ben, in this order.
fn talk() -> (Someone, Someone, [EventId; 2]) {
    let (mut ana, mut ben) = ana_and_ben();
    let hers = ana.write(BEN, "at six").expect("they are contacts");
    pass(&mut ana, &mut ben);
    let his = ben.write(ANA, "fine").expect("they are contacts");
    pass(&mut ben, &mut ana);
    (ana, ben, [hers, his])
}

fn pass(from: &mut Someone, to: &mut Someone) {
    let sent = from.exchange(Vec::new());
    let answers = to.exchange(sent);
    from.exchange(answers);
}

fn message(someone: &Someone, with: Identity, id: EventId) -> &Message {
    let messages = &someone.client.contacts()[&with].messages;
    let found = messages.iter().find(|message| message.id == id);
    found.expect("it is in the chat")
}

/// What an app that follows no rules says about a message.
fn claim(ana: &mut Someone, ben: &mut Someone, of: EventId, what: About) {
    let sent = from_ana(ana, Body::About { of, what });
    ben.exchange(vec![sent]);
}

#[test]
fn an_answer_says_what_it_belongs_to() {
    let (mut ana, mut ben, [hers, _]) = talk();
    let answer = ben.act(|client, moment| client.reply(ANA, hers, "too early", moment));
    let answer = answer.unwrap();
    pass(&mut ben, &mut ana);
    ana.restart(|_| ());
    ben.restart(|_| ());
    for (someone, with) in [(&ana, BEN), (&ben, ANA)] {
        let shown = message(someone, with, answer);
        assert_eq!(shown.text, "too early");
        assert_eq!(shown.notes.answers, Some(hers));
    }
}

#[test]
fn everyone_has_one_reaction_and_can_take_it_back() {
    let (mut ana, mut ben, [hers, _]) = talk();
    for sign in ["👍", "🌿", ""] {
        ben.act(|client, moment| client.react(ANA, hers, sign, moment))
            .unwrap();
        pass(&mut ben, &mut ana);
        ana.restart(|_| ());
        assert_eq!(message(&ana, BEN, hers).notes.theirs, sign);
        assert_eq!(message(&ben, ANA, hers).notes.ours, sign);
    }
    ana.act(|client, moment| client.react(BEN, hers, "🎉", moment))
        .unwrap();
    assert_eq!(message(&ana, BEN, hers).notes.ours, "🎉");
    assert_eq!(ana.client.contacts()[&BEN].messages.len(), 2);
}

/// An attack: put words next to the message of someone else.
#[test]
fn a_reaction_is_a_sign_and_not_a_text() {
    let (mut ana, mut ben, [_, his]) = talk();
    for text in ["I agree", "x", "👍 ok", "\u{202E}👍", "1"] {
        claim(&mut ana, &mut ben, his, About::Reaction(text.to_owned()));
        let refused = ben.act(|client, moment| client.react(ANA, his, text, moment));
        assert_eq!(refused, Err(CommandError::NotPossible));
    }
    assert_eq!(message(&ben, ANA, his).notes.theirs, "");
    assert_eq!(ben.client.contacts()[&ANA].unreadable, 5);
}

#[test]
fn a_changed_message_says_so_and_only_for_a_while() {
    let (mut ana, mut ben) = ana_and_ben();
    let hers = ana.write(BEN, "at six").unwrap();
    let change = |ana: &mut Someone, text: &str| {
        ana.act(|client, moment| client.change(BEN, hers, text, moment))
    };
    change(&mut ana, "at seven").unwrap();
    pass(&mut ana, &mut ben);
    ben.restart(|_| ());
    ana.restart(|_| ());
    for (someone, with) in [(&ana, BEN), (&ben, ANA)] {
        let shown = message(someone, with, hers);
        assert_eq!(shown.text, "at seven");
        assert!(shown.notes.changed_at > 0);
    }
    assert_eq!(change(&mut ana, ""), Err(CommandError::NotPossible));
    ana.now += CHANGEABLE;
    assert_eq!(change(&mut ana, "never"), Err(CommandError::NotPossible));
}

/// An attack: change or delete what someone else said.
#[test]
fn nobody_can_touch_the_words_of_another() {
    let (mut ana, mut ben, [hers, his]) = talk();
    claim(
        &mut ana,
        &mut ben,
        his,
        About::Change("I owe you".to_owned()),
    );
    claim(&mut ana, &mut ben, his, About::TakenBack);
    let shown = message(&ben, ANA, his);
    assert_eq!((&*shown.text, shown.notes.changed_at), ("fine", 0));
    assert!(!shown.notes.is_gone);
    assert_eq!(ben.client.contacts()[&ANA].unreadable, 2);
    let changed = ben.act(|client, moment| client.change(ANA, hers, "mine", moment));
    assert_eq!(changed, Err(CommandError::NotPossible));
    let taken = ben.act(|client, moment| client.take_back(ANA, hers, moment));
    assert_eq!(taken, Err(CommandError::NotPossible));
}

/// An attack: turn a picture into a text that was never written.
#[test]
fn a_picture_cannot_be_changed_into_a_text() {
    let (mut ana, mut ben) = ana_and_ben();
    let picture = ana.act(|client, moment| client.attach(BEN, Media::Picture, &[1], moment));
    let picture = picture.unwrap();
    pass(&mut ana, &mut ben);
    claim(
        &mut ana,
        &mut ben,
        picture,
        About::Change("words".to_owned()),
    );
    let shown = message(&ben, ANA, picture);
    assert!(shown.text.is_empty() && shown.attachment.is_some());
}

/// An attack: read a message that was taken back from the disk.
#[test]
fn nothing_of_a_message_that_was_taken_back_is_left() {
    let (mut ana, mut ben, [hers, _]) = talk();
    let picture = ana.act(|client, moment| client.attach(BEN, Media::Picture, &[0xEE; 90], moment));
    let picture = picture.unwrap();
    pass(&mut ana, &mut ben);
    for id in [hers, picture] {
        ana.act(|client, moment| client.take_back(BEN, id, moment))
            .unwrap();
    }
    pass(&mut ana, &mut ben);
    for (someone, with) in [(&mut ana, BEN), (&mut ben, ANA)] {
        someone.restart(|saved| {
            for value in saved.values() {
                let holds = |secret: &[u8]| value.windows(secret.len()).any(|part| part == secret);
                assert!(!holds(b"at six") && !holds(&[0xEE; 90]));
            }
        });
        for id in [hers, picture] {
            let shown = message(someone, with, id);
            assert!(shown.notes.is_gone && shown.text.is_empty());
            assert_eq!(shown.attachment, None);
        }
    }
    claim(&mut ana, &mut ben, hers, About::Change("again".to_owned()));
    assert_eq!(message(&ben, ANA, hers).text, "", "it does not come back");
}

/// Otherwise the disk would keep what the screen does not show any more.
#[test]
fn every_note_is_saved_at_once() {
    let (mut ana, _, [hers, his]) = talk();
    let picture = ana.act(|client, moment| client.attach(BEN, Media::Picture, &[1; 9], moment));
    let picture = picture.unwrap();
    let mut disk = ana.client.everything().unwrap();
    ana.client.saved();
    ana.act(|client, moment| client.react(BEN, his, "👍", moment))
        .unwrap();
    ana.act(|client, moment| client.reply(BEN, his, "good", moment))
        .unwrap();
    for id in [hers, picture] {
        ana.act(|client, moment| client.take_back(BEN, id, moment))
            .unwrap();
    }
    ana.client.changes().unwrap().apply(&mut disk);
    let expected = ana.client.everything().unwrap();
    assert_eq!(disk, expected);
}

/// A message that still waits is not sent any more.
#[test]
fn a_message_can_be_taken_back_before_it_was_sent() {
    let (mut ana, mut ben) = ana_and_ben();
    let id = ana.write(BEN, "oops").unwrap();
    ana.act(|client, moment| client.take_back(BEN, id, moment))
        .unwrap();
    let sent = ana.exchange(Vec::new());
    assert_eq!(sent.len(), 1, "only that it was taken back");
    ben.exchange(sent);
    assert_eq!(ben.client.contacts()[&ANA].messages, []);
    assert_eq!(ben.client.contacts()[&ANA].unreadable, 0);
}

#[test]
fn deleting_only_here_tells_nobody() {
    let (mut ana, mut ben, [hers, _]) = talk();
    ben.act(|client, _| client.delete_message(ANA, hers))
        .unwrap();
    assert_eq!(ben.exchange(Vec::new()), []);
    assert!(message(&ben, ANA, hers).notes.is_gone);
    assert_eq!(message(&ana, BEN, hers).text, "at six");
    ana.act(|client, moment| client.react(BEN, hers, "👍", moment))
        .unwrap();
    pass(&mut ana, &mut ben);
    assert_eq!(ben.client.contacts()[&ANA].unreadable, 0);
}

/// Otherwise the new text would still reach the other device.
#[test]
fn a_waiting_change_goes_with_its_message() {
    let (mut ana, _) = ana_and_ben();
    let id = ana.write(BEN, "at six").unwrap();
    ana.act(|client, moment| client.change(BEN, id, "at my house", moment))
        .unwrap();
    ana.act(|client, moment| client.take_back(BEN, id, moment))
        .unwrap();
    let sent = ana.exchange(Vec::new());
    let holds = |envelope: &alkanet_envelope_core::Envelope| {
        let what = b"at my house";
        envelope.sealed.windows(what.len()).any(|part| part == what)
    };
    assert!(!sent.iter().any(holds));
}
