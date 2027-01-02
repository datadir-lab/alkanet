// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Attacks with a stolen phrase or main device.

use crate::people::*;
use alkanet_identity_core::{Refused, Term};

#[test]
fn the_phrase_ends_the_power_of_a_stolen_phone() {
    let (mut owner, mut ben) = owner_and_ben();
    let thief = owner.clone();
    let taken = thief.list(PHONE, 1_000, NOW, &[PHONE, EVIL]);
    ben.learn(taken, NOW, &Checker).unwrap();
    owner.recover(PHRASE, PHRASE, NEW_PHONE);
    let news = ben
        .learn(
            owner.list(NEW_PHONE, 1, NOW, &[NEW_PHONE, LAPTOP]),
            NOW,
            &Checker,
        )
        .unwrap();
    assert!(news.main_replaced && !news.phrase_replaced);
    assert_eq!(news.removed, identities(&[PHONE, EVIL]));
    refuses(
        &mut ben,
        thief.list(PHONE, u64::MAX, NOW, &[PHONE]),
        Refused::Old,
    );
    let new_term_old_phone = owner.list(PHONE, 2, NOW, &[PHONE]);
    refuses(&mut ben, new_term_old_phone, Refused::Invalid);
    assert_eq!(ben.devices(NOW), identities(&[NEW_PHONE, LAPTOP]));
}

#[test]
fn a_replaced_phrase_never_takes_the_account_back() {
    let (mut owner, mut ben) = owner_and_ben();
    let mut thief = owner.clone();
    owner.recover(PHRASE, NEW_PHRASE, PHONE);
    let news = ben.learn(owner.list(PHONE, 1, NOW, &[PHONE]), NOW, &Checker);
    assert!(news.unwrap().phrase_replaced);

    let mut after = owner.clone();
    after.recover(PHRASE, EVIL_PHRASE, EVIL);
    refuses(
        &mut ben,
        after.list(EVIL, 1, NOW, &[EVIL]),
        Refused::Invalid,
    );
    assert!(!ben.is_blocked());

    for _ in 0..3 {
        thief.recover(
            if thief.terms.len() == 1 {
                PHRASE
            } else {
                EVIL_PHRASE
            },
            EVIL_PHRASE,
            EVIL,
        );
        refuses(
            &mut ben,
            thief.list(EVIL, 1, NOW, &[EVIL]),
            Refused::Conflict,
        );
        assert!(ben.is_blocked(), "the phrase is in two hands");
    }
    ben.unblock();
    assert_eq!(ben.devices(NOW), identities(&[PHONE]));
}

#[test]
fn a_stolen_phone_cannot_replace_the_phrase() {
    let (owner, mut ben) = owner_and_ben();
    let mut thief = owner;
    thief.recover(PHONE, EVIL_PHRASE, PHONE);
    refuses(
        &mut ben,
        thief.list(PHONE, 1, NOW, &[PHONE]),
        Refused::Invalid,
    );
}

#[test]
fn terms_cannot_be_skipped_repeated_or_reordered() {
    let (mut owner, mut ben) = owner_and_ben();
    owner.recover(PHRASE, PHRASE, NEW_PHONE);
    owner.recover(PHRASE, PHRASE, LAPTOP);
    let good = owner.list(LAPTOP, 1, NOW, &[LAPTOP]);
    let change = |edit: fn(&mut Vec<Term>)| {
        let mut proof = good.clone();
        edit(&mut proof.terms);
        proof
    };
    for proof in [
        change(|terms| drop(terms.remove(1))),
        change(|terms| terms.swap(1, 2)),
        change(|terms| terms.push(terms[2].clone())),
        // Without the first two terms, the third does not follow the one that Ben knows (ADR-0075).
        change(|terms| drop(terms.drain(..2))),
    ] {
        refuses(&mut ben, proof, Refused::Invalid);
    }
    assert!(ben.learn(good, NOW, &Checker).unwrap().main_replaced);
}
