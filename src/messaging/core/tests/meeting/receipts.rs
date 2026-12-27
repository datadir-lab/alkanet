// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What the times of receipts, and the space in mailboxes, tell about us. See ADR-0032.

use crate::people::*;
use alkanet_envelope_core::{Body, Envelope};

const MINUTE: u64 = 60_000;

/// Ben has written `count` messages, and Ana's app has just fetched them.
fn fetched(count: usize) -> (Someone, Someone, u64) {
    fetched_with(count, 0)
}

fn fetched_with(count: usize, luck: u64) -> (Someone, Someone, u64) {
    let (mut ana, mut ben) = ana_and_ben();
    ana.random.0 ^= luck;
    for _ in 0..count {
        ben.write(ANA, "hi").expect("they are contacts");
    }
    let rounds = (0..count).flat_map(|_| ben.exchange_at_once(Vec::new()));
    let sent: Vec<_> = rounds.collect();
    assert_eq!(sent.len(), count);
    ana.now += MINUTE;
    let start = ana.now;
    assert_eq!(ana.exchange_at_once(sent), []);
    assert_eq!(ana.texts(BEN).len(), count);
    (ana, ben, start)
}

/// Lets time pass in small steps until Ana sends something.
fn until_sent(ana: &mut Someone) -> Vec<Envelope> {
    loop {
        ana.now += 1_000;
        assert!(ana.now < 60 * MINUTE, "nothing was sent");
        let sent = ana.exchange_at_once(Vec::new());
        if !sent.is_empty() {
            return sent;
        }
    }
}

#[test]
fn receipts_wait_and_come_together() {
    let (mut ana, mut ben, start) = fetched(3);
    ana.restart(|_| ());
    let sent = until_sent(&mut ana);
    let waited = ana.now - start;
    assert!((MINUTE..7 * MINUTE).contains(&waited), "{waited}");
    assert_eq!(sent.len(), 1, "one receipt for three messages");
    let Body::Delivered(ids) = body(&sent[0]) else {
        panic!("this is not a receipt");
    };
    let written = ben.client.contacts()[&ANA].messages.iter();
    assert_eq!(ids, written.map(|message| message.id).collect::<Vec<_>>());
    ben.exchange(sent);
    let mut states = ben.client.contacts()[&ANA].messages.iter();
    assert!(states.all(|message| message.state == alkanet_messaging_core::State::Delivered));
}

/// Eve writes while Ana's device is off, and guesses from the receipt whether it was switched on two minutes
/// earlier or later. With receipts at once, she would always be right.
#[test]
fn receipts_come_at_irregular_times() {
    let mut waits: Vec<u64> = (0..200)
        .map(|round: u64| {
            let (mut ana, _, fetched) = fetched_with(1, round * 0x9E37_79B1);
            until_sent(&mut ana);
            ana.now - fetched
        })
        .collect();
    waits.sort_unstable();
    let (first, last) = (waits[0], waits[waits.len() - 1]);
    assert!(first >= MINUTE && last > 4 * MINUTE, "{first} to {last}");
    let earlier = waits.iter().filter(|wait| **wait + 2 * MINUTE <= last);
    let hidden = waits.iter().filter(|wait| **wait >= first + 2 * MINUTE);
    let unclear = earlier.count().min(hidden.count());
    assert!(
        unclear * 3 > waits.len(),
        "only {unclear} of 200 could be either"
    );
}

/// The size of a receipt must not tell a relay how many messages it is for.
#[test]
fn receipts_for_one_and_for_many_messages_have_the_same_size() {
    let sizes = |count: usize| {
        let (mut ana, _, _) = fetched(count);
        let sent = until_sent(&mut ana).into_iter();
        sent.map(|envelope| envelope.sealed.len())
            .collect::<Vec<_>>()
    };
    assert_eq!(sizes(1), sizes(10));
    assert_eq!(sizes(11).len(), 2);
}

#[test]
fn without_receipts_nothing_is_told_not_even_later() {
    let (mut ana, mut ben, _) = fetched(1);
    ana.client.set_receipts(BEN, false).unwrap();
    ana.restart(|_| ());
    ben.write(ANA, "are you there?").unwrap();
    let mut sent = ana.exchange(ben.exchange(Vec::new()));
    ana.now += 60 * MINUTE;
    sent.extend(ana.exchange(Vec::new()));
    assert_eq!(sent, []);
    ana.client.set_receipts(BEN, true).unwrap();
    ana.now += 60 * MINUTE;
    assert_eq!(ana.exchange(Vec::new()), [], "old ones are not told later");
}

/// They see that we are there anyway.
#[test]
fn an_answer_brings_the_receipts_with_it() {
    let (mut ana, _, _) = fetched(2);
    ana.write(BEN, "hello").unwrap();
    let sent = ana.exchange_at_once(Vec::new());
    let [text, receipt] = [body(&sent[0]), body(&sent[1])];
    assert!(matches!(text, Body::Text(_)), "{text:?}");
    assert!(matches!(receipt, Body::Delivered(ids) if ids.len() == 2));
}

/// Eve fills the mailbox of an unused invite with damaged messages. If we fetched them, she would see free space.
#[test]
fn an_invite_is_looked_into_only_until_the_first_message() {
    let (mut ana, mut eve) = (Someone::new(ANA), Someone::new(EVE));
    let invite = ana.invite_for("Ben");
    eve.accept(&invite).unwrap();
    let hello = eve.exchange(Vec::new()).remove(0);
    let mut damaged = hello.clone();
    damaged.sealed = vec![0; 100];
    ana.exchange_at_once(vec![damaged]);
    ana.restart(|_| ());
    ana.now += 60 * MINUTE;
    assert_eq!(
        ana.relays(),
        Vec::<String>::new(),
        "nothing is fetched or deleted"
    );
    assert!(ana.client.open_invites()[0].spoiled, "Ana sees why");
    ana.exchange(vec![hello]);
    assert_eq!(ana.standing(EVE), None);
    ana.client.withdraw(invite.address).unwrap();
}
