// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Someone copies a device's folder and passphrase and runs both copies (ADR-0072, threat T06). Every contact that
//! both write to notices it, and so do the account's own other devices. A copy that only reads is not noticed.

use crate::devices::{second_device, travel};
use crate::people::*;
use alkanet_crypto_core::Identity;
use alkanet_envelope_core::{Envelope, Event};
use alkanet_messaging_core::{Change, Client, CommandError, Records, Standing};

const ANA_LAPTOP: Identity = Identity([21; 33]);

/// What is on the disk, as whoever copies the folder gets it.
fn saved(someone: &mut Someone) -> Records {
    someone.keep_pieces();
    let mut saved = someone.client.everything().expect("it can be saved");
    saved.extend(someone.pieces.clone());
    saved
}

/// The same device a second time, with the same keys and sessions, as the real attack.
fn copy(someone: &mut Someone) -> Someone {
    let saved = saved(someone);
    let mut copy = Someone::with_random(someone.client.me(), 77_000);
    copy.now = someone.now;
    let restored = copy.act(|_, moment| Client::restore(&saved, moment));
    copy.client = restored.expect("nothing is damaged").expect("not empty");
    copy
}

fn is_copied(someone: &Someone, with: Identity) -> bool {
    someone.client.contacts()[&with].is_copied()
}

fn lines(someone: &Someone, with: Identity) -> Vec<Change> {
    let lines = someone.client.contacts()[&with].lines.iter();
    lines.map(|line| line.change).collect()
}

fn sent(someone: &mut Someone, text: &str) -> Vec<Envelope> {
    someone.write(BEN, text).expect("Ben is known");
    someone.exchange(Vec::new())
}

fn assert_blocked(ben: &mut Someone) {
    assert!(
        is_copied(ben, ANA),
        "ADR-0072: a copy that writes is noticed"
    );
    assert_eq!(ben.standing(ANA), Some(Standing::Blocked));
    assert_eq!(ben.write(ANA, "hi"), Err(CommandError::Blocked));
    assert!(lines(ben, ANA).contains(&Change::Copied));
}

/// Both copies continue the same session, so the second message has a message key that was used. Signal's library
/// calls it repeated; its bytes differ from the first, so it is a fork.
#[test]
fn a_copy_with_the_same_message_key_is_noticed() {
    let (mut ana, mut ben) = ana_and_ben();
    let mut thief = copy(&mut ana);
    ben.exchange(sent(&mut ana, "from Ana"));
    ben.exchange(sent(&mut thief, "from the thief"));
    assert_blocked(&mut ben);
    assert_eq!(ben.texts(ANA), ["from Ana"]);
}

/// Once the copy's session moved on, its messages open, and their numbers tell.
#[test]
fn a_copy_that_moved_on_is_noticed_by_its_numbers() {
    let (mut ana, mut ben) = ana_and_ben();
    let mut thief = copy(&mut ana);
    ben.exchange(sent(&mut ana, "from Ana"));
    let mut first = sent(&mut thief, "lost");
    first.extend(sent(&mut thief, "from the thief"));
    // The relay loses the copy's first message, whose key Ana used too.
    let second: Vec<Envelope> = first.into_iter().skip(1).collect();
    assert_eq!(second.len(), 1);
    ben.exchange(second);
    assert_blocked(&mut ben);
}

#[test]
fn the_same_bytes_again_from_a_relay_say_nothing() {
    let (mut ana, mut ben) = ana_and_ben();
    let once = sent(&mut ana, "hello");
    ben.exchange(once.clone());
    ben.exchange(once.clone());
    ben.restart(|_| ());
    ben.exchange(once);
    assert!(!is_copied(&ben, ANA));
    assert_eq!(ben.texts(ANA), ["hello"]);
}

#[test]
fn gaps_and_late_messages_say_nothing() {
    let (mut ana, mut ben) = ana_and_ben();
    let [one, two, three] = ["one", "two", "three"].map(|text| sent(&mut ana, text));
    ben.exchange(three);
    ben.exchange(one);
    assert!(!is_copied(&ben, ANA));
    ben.exchange(two);
    assert!(!is_copied(&ben, ANA));
    assert_eq!(ben.texts(ANA), ["three", "one", "two"]);
}

/// A copy cannot escape by writing an event of an older version, without numbers.
#[test]
fn an_older_version_after_numbered_events_is_noticed() {
    let (mut ana, mut ben) = ana_and_ben();
    let numbered = sent(&mut ana, "numbered");
    ben.exchange(numbered);
    let envelope = &sent(&mut ana, "older")[0];
    let mut event = Event::decode(event_bytes(&envelope.sealed)).expect("not encrypted");
    assert!(event.chain.is_some(), "version 3 is written");
    event.chain = None;
    let older = Envelope {
        sealed: [&ANA.0[..], &event.encode().expect("small enough")].concat(),
        ..envelope.clone()
    };
    ben.exchange(vec![older]);
    assert_blocked(&mut ben);
}

#[test]
fn unblocking_lasts_until_the_next_fork() {
    let (mut ana, mut ben) = ana_and_ben();
    let mut thief = copy(&mut ana);
    ben.exchange(sent(&mut ana, "from Ana"));
    ben.exchange(sent(&mut thief, "first"));
    assert_blocked(&mut ben);
    ben.restart(|_| ());
    assert!(is_copied(&ben, ANA), "it lasts");
    ben.client
        .unblock(ANA, ben.now)
        .expect("the person asked Ana");
    assert!(!is_copied(&ben, ANA));
    assert_eq!(ben.standing(ANA), Some(Standing::Confirmed));
    assert_eq!(
        ben.client.unblock(ANA, ben.now),
        Err(CommandError::NotPossible)
    );
    ben.exchange(sent(&mut ana, "again from Ana"));
    assert!(!is_copied(&ben, ANA));
    ben.exchange(sent(&mut thief, "second"));
    assert_blocked(&mut ben);
    let copied = lines(&ben, ANA)
        .iter()
        .filter(|line| **line == Change::Copied)
        .count();
    assert_eq!(copied, 2);
}

/// A crash between saving the number and sending: the restarted device sends the saved bytes, with the same number.
#[test]
fn a_crash_without_old_files_reuses_no_number() {
    let (mut ana, mut ben) = ana_and_ben();
    ana.write(BEN, "before the crash").expect("Ben is known");
    ana.restart(|_| ());
    ben.exchange(ana.exchange(Vec::new()));
    ben.exchange(sent(&mut ana, "after the crash"));
    assert!(!is_copied(&ben, ANA));
    assert_eq!(ben.texts(ANA), ["before the crash", "after the crash"]);
}

/// Putting back older files looks exactly like a copy, and is noticed when the device writes. The warning names it
/// as a possible cause.
#[test]
fn putting_back_an_older_state_is_noticed() {
    let (mut ana, mut ben) = ana_and_ben();
    let older = saved(&mut ana);
    ben.exchange(sent(&mut ana, "sent before the old files came back"));
    ana.restart(|saved| *saved = older);
    ben.exchange(sent(&mut ana, "sent after"));
    assert_blocked(&mut ben);
}

/// Ana's laptop is copied, and both copies write to Ben. Ben's chat is blocked, and Ana's phone shows which of
/// her devices runs twice, in the device list and in the chat.
#[test]
fn a_copy_of_an_own_device_is_noticed_by_the_other_devices() {
    let (mut ana, mut ben) = (Someone::new(ANA), Someone::new(BEN));
    let mut laptop = second_device(&mut ana, ANA_LAPTOP);
    travel(&mut [&mut ana, &mut laptop, &mut ben], 4, |all| all);
    let invite = ana.invite();
    assert_eq!(ben.accept(&invite), Ok(ANA));
    travel(&mut [&mut ana, &mut laptop, &mut ben], 4, |all| all);
    assert_eq!(ana.allow(BEN), Ok(()));
    travel(&mut [&mut ana, &mut laptop, &mut ben], 12, |all| all);
    let mut thief = copy(&mut laptop);
    laptop.write(BEN, "from the laptop").expect("Ben is known");
    travel(&mut [&mut ana, &mut laptop, &mut ben], 4, |all| all);
    assert_eq!(ana.client.copied_devices(), []);
    thief.write(BEN, "from the copy").expect("Ben is known");
    thief.write(BEN, "and more").expect("Ben is known");
    travel(&mut [&mut ana, &mut thief, &mut ben], 4, |all| all);
    assert_eq!(ana.client.copied_devices(), [ANA_LAPTOP], "ADR-0072");
    assert_eq!(ana.client.contacts()[&BEN].own_copied(), [ANA_LAPTOP]);
    assert!(
        !is_copied(&ana, BEN),
        "nothing is blocked on our own devices"
    );
    assert!(is_copied(&ben, ANA));
    ana.restart(|_| ());
    assert_eq!(ana.client.copied_devices(), [ANA_LAPTOP], "it lasts");
}

/// The limit: a copy that only reads is not noticed.
#[test]
fn a_copy_that_only_reads_is_not_noticed() {
    let (mut ana, mut ben) = ana_and_ben();
    let mut thief = copy(&mut ana);
    ben.write(ANA, "for Ana").expect("Ana is known");
    let to_ana = ben.exchange(Vec::new());
    thief.exchange(to_ana.clone());
    ana.exchange(to_ana);
    ben.exchange(sent(&mut ana, "an answer"));
    assert!(!is_copied(&ben, ANA));
    assert_eq!(thief.texts(BEN), ["for Ana"]);
}
