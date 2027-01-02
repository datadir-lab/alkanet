// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The recovery phrase of our account: sealed until it is written down, then gone; accounts from before phrases
//! move to one in a new term, and contacts see one line. See section 2 of the spec about several devices.

use crate::people::*;
use crate::plain::Counter;
use alkanet_crypto_core::{AccountKey, Moment, PhraseKey};
use alkanet_envelope_core::{Known, Writer};
use alkanet_identity_core::NotWritten;
use alkanet_messaging_core::{Change, Client, Place, Records};

const RECOVERY: u8 = 9;

fn place(kind: u8) -> Place {
    Place {
        chat: None,
        key: vec![kind],
    }
}

fn words(someone: &Someone) -> Vec<String> {
    let phrase = someone.client.phrase().expect("not written down yet");
    phrase.words().split(' ').map(String::from).collect()
}

/// The 16 bytes of the pending phrase, as they are sealed in the recovery part.
fn secret(saved: &Records) -> Vec<u8> {
    let record = &saved[&place(RECOVERY)];
    let start = [empty(), vec![2]].concat();
    assert_eq!(
        record[..start.len()],
        start,
        "version, no old key, a phrase"
    );
    record[start.len()..].to_vec()
}

/// The version and an empty old key: the whole record once the phrase is written down.
fn empty() -> Vec<u8> {
    Writer::new().byte(1).sized(&[]).finish()
}

fn write_down(someone: &mut Someone) {
    let asked = someone.act(|client, moment| client.ask_phrase(moment.random));
    let asked = asked.expect("the phrase is not written down yet");
    let words = words(someone);
    let typed = asked.map(|position| words[position - 1].clone());
    let typed = [&*typed[0], &*typed[1], &*typed[2]];
    let answer = someone.act(|client, moment| client.answer_phrase(typed, moment.random));
    assert_eq!(answer, Ok(()));
}

/// Turns what was saved into what a version before phrases saved: the recovery key itself, made at random.
fn as_before_phrases(saved: &mut Records) {
    let secret: [u8; 16] = secret(saved).try_into().expect("16 bytes");
    let key = crate::plain::Key::from_phrase(&secret);
    let old = Writer::new().byte(1).sized(key.save().expose());
    saved.insert(place(RECOVERY), old.finish());
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

#[test]
fn a_new_account_keeps_its_phrase_sealed_until_it_is_written_down() {
    let mut ana = Someone::new(ANA);
    assert!(ana.client.phrase_pending());
    let before = words(&ana);
    ana.restart(|_| {});
    assert!(ana.client.phrase_pending());
    assert_eq!(words(&ana), before, "the same words come back");
    write_down(&mut ana);
    assert!(!ana.client.phrase_pending() && ana.client.phrase().is_none());
    let saved = ana.client.everything().unwrap();
    assert_eq!(
        saved[&place(RECOVERY)],
        empty(),
        "nothing left of the recovery key"
    );
    ana.restart(|_| {});
    assert!(!ana.client.phrase_pending());
    // Still the main device: it can show its account to someone new.
    let mut eve = Someone::new(EVE);
    meet(&mut ana, &mut eve, ANA);
    assert!(eve.account_of(ANA).is_some(), "Eve knows Ana's account");
}

#[test]
fn wrong_words_change_nothing() {
    let mut ana = Someone::new(ANA);
    let asked = ana
        .act(|client, moment| client.ask_phrase(moment.random))
        .unwrap();
    let answer = ana.act(|client, moment| client.answer_phrase(["a", "b", "c"], moment.random));
    let Err(NotWritten::Wrong(next)) = answer else {
        panic!("wrong words are refused");
    };
    assert!(ana.client.phrase_pending());
    let again = ana.act(|client, moment| client.ask_phrase(moment.random));
    assert_eq!(again, Some(next));
    assert!(asked.iter().all(|position| (1..=12).contains(position)));
    write_down(&mut ana);
}

#[test]
fn an_old_account_moves_to_a_phrase_and_its_contacts_see_one_line() {
    let (mut ana, mut ben) = ana_and_ben();
    write_down(&mut ben);
    let account = ben.account_of(ANA);
    ana.restart(as_before_phrases);
    assert!(
        ana.client.phrase_pending(),
        "the new phrase waits to be written down"
    );
    let saved = ana.client.everything().unwrap();
    assert_eq!(secret(&saved).len(), 16, "no old key is kept");
    let sent = ana.exchange(Vec::new());
    ben.exchange(sent);
    assert_eq!(
        ben.account_of(ANA),
        account,
        "the same account and safety code"
    );
    let known = ben.client.contacts()[&ANA].known_list();
    assert_eq!(known, Some(Known { term: 2, number: 2 }));
    let lines = &ben.client.contacts()[&ANA].lines;
    let changes: Vec<Change> = lines.iter().map(|line| line.change).collect();
    assert_eq!(changes, [Change::PhraseReplaced]);
    ana.restart(|_| {});
    assert!(ana.client.phrase_pending());
}

/// The account and the phrase are one change: a failed save leaves the old term and the old key on disk, and the
/// next start moves again.
#[test]
fn a_failed_save_during_the_move_leaves_the_old_account_whole() {
    let mut ana = Someone::new(ANA);
    let mut old = ana.client.everything().unwrap();
    as_before_phrases(&mut old);
    let restore = |saved: &Records, start: u64| {
        let moment = Moment {
            now: 1,
            random: &mut Counter(start),
        };
        Client::<crate::plain::Plain>::restore(saved, moment)
            .unwrap()
            .unwrap()
    };
    let moved = restore(&old, 50_000);
    let changes = moved.changes().unwrap();
    assert!(
        changes.records.contains_key(&place(8)) && changes.records.contains_key(&place(RECOVERY))
    );
    // The save fails: the disk still has the old records. The next start moves to another phrase.
    let again = restore(&old, 60_000);
    assert!(again.phrase_pending());
    let mut saved = old.clone();
    again.changes().unwrap().apply(&mut saved);
    let restored = restore(&saved, 70_000);
    let words = |client: &Client<_>| client.phrase().map(|phrase| phrase.words().to_string());
    assert_eq!(
        words(&restored),
        words(&again),
        "the saved phrase fits the newest term"
    );
    assert!(
        restored.changes().unwrap().records.is_empty(),
        "no second move"
    );
    ana.client = restored;
    assert!(ana.client.phrase_pending());
}

/// The words and the bytes they write are only in the sealed recovery part, never in another part or on a relay.
#[test]
fn the_phrase_never_leaves_its_part() {
    let (mut ana, ben) = ana_and_ben();
    let words = words(&ana);
    let saved = ana.client.everything().unwrap();
    let secret = secret(&saved);
    ana.write(BEN, "hello").unwrap();
    let mut seen: Vec<Vec<u8>> = ana
        .exchange(Vec::new())
        .iter()
        .map(|one| one.encode().unwrap())
        .collect();
    seen.extend(
        saved
            .iter()
            .filter(|(at, _)| **at != place(RECOVERY))
            .map(|(_, value)| value.clone()),
    );
    seen.extend(ben.client.everything().unwrap().into_values());
    for bytes in &seen {
        assert!(!contains(bytes, &secret));
        for word in &words {
            assert!(!contains(bytes, format!(" {word} ").as_bytes()));
        }
    }
    let debug = format!("{:?}", ana.client.phrase());
    assert!(words.iter().all(|word| !debug.contains(word.as_str())));
}
