// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Messages that disappear. See ADR-0045.

use crate::people::{ANA, BEN, Someone, ana_and_ben, body, forge};
use alkanet_envelope_core::{About, Body, Life, Media};
use alkanet_messaging_core::Contact;

const DAY: u64 = 24 * 3_600_000;

fn chat(of: &Someone, with: alkanet_crypto_core::Identity) -> &Contact {
    &of.client.contacts()[&with]
}

fn wish(
    who: &mut Someone,
    other: &mut Someone,
    with: alkanet_crypto_core::Identity,
    life: Option<Life>,
) {
    let wished = who.act(|client, moment| client.set_life(with, life, moment));
    wished.expect("they are contacts");
    let sent = who.exchange(Vec::new());
    other.exchange(sent);
}

/// Both asked for a day.
fn brief() -> (Someone, Someone) {
    let (mut ana, mut ben) = ana_and_ben();
    wish(&mut ana, &mut ben, BEN, Some(Life::Day));
    (ana, ben)
}

fn count(of: &Someone, with: alkanet_crypto_core::Identity) -> usize {
    chat(of, with).visible(of.now).count()
}

#[test]
fn a_message_disappears_on_both_devices_and_disks() {
    let (mut ana, mut ben) = brief();
    ana.write(BEN, "the meeting is at six").unwrap();
    let picture = ana.act(|client, moment| client.attach(BEN, Media::Picture, &[77; 9], moment));
    picture.unwrap();
    let sent = ana.exchange(Vec::new());
    ben.exchange(sent);
    assert_eq!((count(&ana, BEN), count(&ben, ANA)), (2, 2));
    for (who, with) in [(&mut ana, BEN), (&mut ben, ANA)] {
        let mut disk = who.client.everything().unwrap();
        who.client.saved();
        who.now += DAY;
        assert_eq!(count(who, with), 0, "not even before it is erased");
        who.exchange(Vec::new());
        who.client.changes().unwrap().apply(&mut disk);
        let expected = who.client.everything().unwrap();
        assert_eq!(disk, expected);
        let holds = |what: &[u8]| {
            disk.values()
                .any(|one| one.windows(what.len()).any(|part| part == what))
        };
        assert!(!holds(b"meeting") && !holds(&[77; 9]));
        assert!(
            chat(who, with)
                .messages
                .iter()
                .all(|message| message.at == 0)
        );
        who.restart(|_| ());
        assert_eq!((count(who, with), chat(who, with).unread()), (0, 0));
    }
}

/// Otherwise one person could keep what the other wanted to disappear.
#[test]
fn nobody_can_make_the_messages_of_another_stay() {
    let (mut ana, mut ben) = brief();
    for longer in [None, Some(Life::Quarter)] {
        wish(&mut ben, &mut ana, ANA, longer);
        assert_eq!(chat(&ana, BEN).wishes.life(), Some(Life::Day));
        assert_eq!(chat(&ben, ANA).wishes.life(), Some(Life::Day));
    }
    wish(&mut ana, &mut ben, BEN, Some(Life::Week));
    assert_eq!(chat(&ben, ANA).wishes.life(), Some(Life::Week));
    wish(&mut ana, &mut ben, BEN, None);
    assert_eq!(chat(&ben, ANA).wishes.life(), Some(Life::Quarter));
}

#[test]
fn what_was_written_before_stays() {
    let (mut ana, mut ben) = ana_and_ben();
    ana.write(BEN, "before").unwrap();
    wish(&mut ana, &mut ben, BEN, Some(Life::Day));
    ana.now += 2 * DAY;
    ana.exchange(Vec::new());
    assert_eq!(count(&ana, BEN), 1);
}

/// A relay can keep a message for longer than a day.
#[test]
fn a_late_message_can_still_be_read() {
    let (mut ana, mut ben) = brief();
    ana.write(BEN, "late").unwrap();
    let sent = ana.exchange(Vec::new());
    ben.now += 3 * DAY;
    ben.exchange(sent);
    assert_eq!(count(&ben, ANA), 1);
}

/// Otherwise a message would be sent after its author sees it no more.
#[test]
fn what_waits_too_long_is_never_sent() {
    let (mut ana, _) = brief();
    ana.write(BEN, "too late").unwrap();
    ana.now += DAY;
    assert_eq!(ana.exchange(Vec::new()), []);
}

/// The time belongs to the author of a message, and cannot be put on ours.
#[test]
fn nobody_can_make_our_older_messages_disappear() {
    let (mut ana, mut ben) = ana_and_ben();
    let ours = ana.write(BEN, "keep this").unwrap();
    let sent = ana.exchange(Vec::new());
    ben.exchange(sent);
    ben.write(ANA, "x").unwrap();
    let sent = ben.exchange(Vec::new());
    let piece = Body::Piece {
        media: Media::Picture,
        of: ours,
        part: 0,
        parts: 1,
        bytes: vec![1],
    };
    let brief = Body::Brief {
        life: Life::Day,
        body: Box::new(piece),
    };
    let last = sent.last().expect("one was sent");
    let forged = forge(last, BEN, last, brief);
    ana.exchange(vec![forged]);
    ana.now += 2 * DAY;
    ana.exchange(Vec::new());
    assert_eq!(chat(&ana, BEN).messages[0].text, "keep this");
}

#[test]
fn an_answer_disappears_too() {
    let (mut ana, mut ben) = brief();
    let id = ana.write(BEN, "six?").unwrap();
    ana.act(|client, moment| client.reply(BEN, id, "or seven", moment))
        .unwrap();
    let sent = ana.exchange(Vec::new());
    let is_brief = |one: &_| {
        matches!(body(one), Body::Brief { body, .. }
        if matches!(*body, Body::Text(_) | Body::About { what: About::Reply(_), .. }))
    };
    assert_eq!(sent.iter().filter(|one| is_brief(one)).count(), 2);
    ben.exchange(sent);
    ben.now += DAY;
    assert_eq!(count(&ben, ANA), 0);
}
