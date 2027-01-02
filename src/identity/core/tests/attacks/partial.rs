// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Attacks with partial proofs: a contact is sent only the terms it does not know (ADR-0075).

use crate::people::*;
use alkanet_identity_core::{Account, Known, News, Refused};

#[test]
fn a_contact_learns_a_new_term_from_only_that_term() {
    let (mut owner, mut ben) = owner_and_ben();
    owner.recover(PHRASE, PHRASE, NEW_PHONE);
    owner.recover(PHRASE, PHRASE, LAPTOP);
    ben.learn(owner.list(LAPTOP, 1, NOW, &[LAPTOP]), NOW, &Checker)
        .unwrap();
    owner.recover(PHRASE, PHRASE, PHONE);
    let partial = owner.list(PHONE, 1, NOW, &[PHONE, LAPTOP]).since(3);
    assert_eq!(partial.terms.len(), 1);
    assert_eq!(partial.account(), None, "a partial proof names no account");
    let news = ben.learn(partial, NOW, &Checker).unwrap();
    assert!(news.main_replaced);
    assert_eq!(
        ben.proof().terms.len(),
        4,
        "strangers still get the whole chain"
    );
    assert_eq!(ben.proof().account(), Some(&owner.account));
    assert_eq!(ben.devices(NOW), identities(&[PHONE, LAPTOP]));

    let weekly = owner.list(PHONE, 2, NOW, &[PHONE, LAPTOP]).since(4);
    assert!(weekly.terms.is_empty(), "only the list");
    assert_eq!(ben.learn(weekly, NOW, &Checker), Ok(News::default()));
    assert_eq!(ben.known(), Known { term: 4, number: 2 });
}

#[test]
fn a_partial_proof_that_does_not_follow_what_is_known_is_refused() {
    let (mut owner, mut ben) = owner_and_ben();
    owner.recover(PHRASE, PHRASE, NEW_PHONE);
    owner.recover(PHRASE, PHRASE, LAPTOP);
    let whole = owner.list(LAPTOP, 1, NOW, &[LAPTOP]);
    refuses(&mut ben, whole.since(2), Refused::Invalid);
    refuses(&mut ben, whole.since(3), Refused::Invalid);
    let met = Account::meet(owner.account.clone(), whole.since(1), NOW, &Checker);
    assert_eq!(
        met,
        Err(Refused::Invalid),
        "a stranger needs the whole chain"
    );
    let mut zero = whole.clone();
    zero.terms[0].number = 0;
    refuses(&mut ben, zero, Refused::Invalid);
    assert!(!ben.is_blocked());
    assert!(
        ben.learn(whole.since(1), NOW, &Checker)
            .unwrap()
            .main_replaced
    );
}

#[test]
fn a_replaced_phrase_cannot_come_back_in_a_partial_proof() {
    let (mut owner, mut ben) = owner_and_ben();
    let mut thief = owner.clone();
    owner.recover(PHRASE, NEW_PHRASE, PHONE);
    ben.learn(owner.list(PHONE, 1, NOW, &[PHONE]).since(1), NOW, &Checker)
        .unwrap();

    let mut jump = owner.clone();
    jump.recover(PHRASE, EVIL_PHRASE, EVIL);
    refuses(
        &mut ben,
        jump.list(EVIL, 1, NOW, &[EVIL]).since(2),
        Refused::Invalid,
    );
    assert!(!ben.is_blocked());

    thief.recover(PHRASE, EVIL_PHRASE, EVIL);
    refuses(
        &mut ben,
        thief.list(EVIL, 1, NOW, &[EVIL]).since(1),
        Refused::Conflict,
    );
    assert!(ben.is_blocked(), "the phrase is in two hands");
}
