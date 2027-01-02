// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Both sides learn the newest device list of the other, even when a relay drops the messages that carry it.
//! See the spec about several devices, section 3, and the threat "a relay hides a newer list".

use crate::people::*;
use alkanet_crypto_core::Identity;
use alkanet_envelope_core::{Body, Envelope, Event, Known};
use alkanet_identity_core::{LIST_COUNTS_FOR, RENEW_AFTER};
use alkanet_messaging_core::{Change, CommandError, Standing};

const DAY: u64 = 24 * 3_600_000;

fn is_account(envelope: &Envelope) -> bool {
    matches!(body(envelope), Body::Account(_))
}

fn known(someone: &Someone, of: Identity) -> Option<Known> {
    someone.client.contacts()[&of].known_list()
}

/// Ana's main device signs a new list at its next start, a week after the last one.
fn renewed(ana: &mut Someone) -> Vec<Envelope> {
    ana.now += RENEW_AFTER + DAY;
    ana.restart(|_| {});
    ana.exchange(Vec::new())
}

#[test]
fn every_event_names_the_lists_that_its_author_knows() {
    let (mut ana, mut ben) = ana_and_ben();
    ben.write(ANA, "hi").unwrap();
    let sent = ben.exchange(Vec::new());
    let event = Event::decode(event_bytes(&sent[0].sealed)).unwrap();
    let lists = event.lists.expect("Ben knows Ana's account");
    assert_eq!(lists.yours, Known { term: 1, number: 1 });
    assert_eq!(lists.mine, Known { term: 1, number: 1 });
    ana.exchange(sent);
    assert_eq!(ana.texts(BEN), ["hi"]);
}

#[test]
fn after_8_days_contacts_have_the_new_list() {
    let (mut ana, mut ben) = ana_and_ben();
    let sent = renewed(&mut ana);
    assert!(sent.iter().any(is_account), "Ana shows the new list");
    ben.exchange(sent);
    assert_eq!(known(&ben, ANA), Some(Known { term: 1, number: 2 }));
    assert_eq!(ben.standing(ANA), Some(Standing::Confirmed));
    assert!(
        ben.client.contacts()[&ANA].lines.is_empty(),
        "the same devices are no news"
    );
}

#[test]
fn a_relay_that_drops_the_new_list_cannot_hide_it() {
    let (mut ana, mut ben) = ana_and_ben();
    let sent = renewed(&mut ana);
    let kept: Vec<Envelope> = sent.into_iter().filter(|one| !is_account(one)).collect();
    ben.exchange(kept);
    assert_eq!(known(&ben, ANA), Some(Known { term: 1, number: 1 }));

    // Ana writes, and names her newer list. Ben waits for it, but a number alone changes nothing.
    ana.write(BEN, "still me").unwrap();
    let text = ana.exchange(Vec::new());
    ben.exchange(text);
    assert!(ben.client.contacts()[&ANA].awaits_list());
    assert_eq!(known(&ben, ANA), Some(Known { term: 1, number: 1 }));

    // Ben's answer names the old list, so Ana shows hers again.
    ben.write(ANA, "who?").unwrap();
    let answer = ben.exchange(Vec::new());
    let again = ana.exchange(answer);
    assert!(again.iter().any(is_account));
    ben.exchange(again);
    assert_eq!(known(&ben, ANA), Some(Known { term: 1, number: 2 }));
    assert!(!ben.client.contacts()[&ANA].awaits_list());
}

#[test]
fn the_list_is_shown_again_at_most_once_a_day() {
    let (mut ana, mut ben) = ana_and_ben();
    let _dropped = renewed(&mut ana);
    let mut shown = 0;
    for text in ["one", "two", "three"] {
        ben.write(ANA, text).unwrap();
        let sent = ben.exchange(Vec::new());
        // Ben never receives anything, as if a relay dropped it.
        shown += ana
            .exchange(sent)
            .iter()
            .filter(|one| is_account(one))
            .count();
    }
    assert_eq!(shown, 1);
    ana.now += DAY;
    ben.write(ANA, "four").unwrap();
    let sent = ben.exchange(Vec::new());
    assert_eq!(
        ana.exchange(sent)
            .iter()
            .filter(|one| is_account(one))
            .count(),
        1
    );
}

#[test]
fn a_far_higher_number_alone_changes_nothing() {
    let (mut ana, mut ben) = ana_and_ben();
    ana.write(BEN, "anything").unwrap();
    let sent = ana.exchange(Vec::new());
    let mut event = Event::decode(event_bytes(&sent[0].sealed)).unwrap();
    let mut lists = event.lists.unwrap();
    lists.mine = Known {
        term: u64::MAX,
        number: u64::MAX,
    };
    lists.yours = lists.mine;
    event.lists = Some(lists);
    let forged = Envelope {
        sealed: [&ANA.0, event.encode().unwrap().as_slice()].concat(),
        ..sent[0].clone()
    };
    let answer = ben.exchange(vec![forged]);
    assert!(ben.client.contacts()[&ANA].awaits_list());
    assert_eq!(known(&ben, ANA), Some(Known { term: 1, number: 1 }));
    assert!(
        !answer.iter().any(is_account),
        "a number from the future asks for nothing"
    );
    assert_eq!(ben.standing(ANA), Some(Standing::Confirmed));
}

#[test]
fn a_contact_who_missed_every_list_for_36_days_sees_why() {
    let (mut ana, mut ben) = ana_and_ben();
    assert!(!ben.client.contacts()[&ANA].list_is_old(ben.now));
    ben.now += LIST_COUNTS_FOR + DAY;
    assert!(ben.client.contacts()[&ANA].list_is_old(ben.now));
    // The only device of Ana is her main device, which still counts.
    ben.write(ANA, "are you there?").unwrap();
    let sent = ben.exchange(Vec::new());
    assert_eq!(sent.len(), 1);
    // Ana's app starts again, signs a new list, and Ben's message names the old one.
    ana.now = ben.now;
    ana.restart(|_| {});
    let shown = ana.exchange(sent);
    assert_eq!(ana.texts(BEN), ["are you there?"]);
    ben.exchange(shown);
    assert!(!ben.client.contacts()[&ANA].list_is_old(ben.now));
}

#[test]
fn an_invalid_list_is_counted_and_is_no_news() {
    let (mut ana, mut ben) = ana_and_ben();
    let bad = from_ana(&mut ana, Body::Account(vec![1, 2, 3]));
    ben.exchange(vec![bad]);
    let contact = &ben.client.contacts()[&ANA];
    assert_eq!(contact.unreadable, 1);
    assert_eq!(contact.lines, []);
    assert_eq!(ben.standing(ANA), Some(Standing::Confirmed));
}

#[test]
fn a_conflict_blocks_until_the_person_has_asked_and_again_when_it_comes_back() {
    let (mut ana, mut ben) = ana_and_ben();
    ben.exchange(vec![crate::blocked::contradiction(&mut ana)]);
    assert_eq!(ben.standing(ANA), Some(Standing::Blocked));
    assert_eq!(
        ben.client.contacts()[&ANA].lines.last().unwrap().change,
        Change::Conflict
    );
    assert_eq!(ben.write(ANA, "secret"), Err(CommandError::Blocked));

    ben.restart(|_| {});
    assert_eq!(ben.standing(ANA), Some(Standing::Blocked), "it lasts");
    ben.act(|client, moment| client.unblock(ANA, moment.now))
        .unwrap();
    assert_eq!(ben.standing(ANA), Some(Standing::Confirmed));
    assert_eq!(
        ben.client.contacts()[&ANA].lines.last().unwrap().change,
        Change::Unblocked
    );
    assert!(ben.write(ANA, "I called you").is_ok());

    ben.exchange(vec![crate::blocked::contradiction(&mut ana)]);
    assert_eq!(ben.standing(ANA), Some(Standing::Blocked));
    let unblocked = ben.act(|client, moment| client.unblock(BEN, moment.now));
    assert_eq!(unblocked, Err(CommandError::UnknownContact));
}

#[test]
fn only_a_contradiction_can_be_unblocked() {
    let (_, mut ben) = ana_and_ben();
    let unblocked = ben.act(|client, moment| client.unblock(ANA, moment.now));
    assert_eq!(unblocked, Err(CommandError::NotPossible));
}

#[test]
fn what_is_known_and_the_lines_survive_a_restart() {
    let (mut ana, mut ben) = ana_and_ben();
    ben.exchange(renewed(&mut ana));
    ben.exchange(vec![crate::blocked::contradiction(&mut ana)]);
    let before = ben.client.contacts()[&ANA].lines.clone();
    ben.restart(|_| {});
    assert_eq!(ben.client.contacts()[&ANA].lines, before);
    assert_eq!(known(&ben, ANA), Some(Known { term: 1, number: 2 }));
}
