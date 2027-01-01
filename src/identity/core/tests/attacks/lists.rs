// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Attacks on the device list.

use crate::people::*;
use alkanet_crypto_core::Signer;
use alkanet_identity_core::{Account, Known, LIST_COUNTS_FOR, News, Proof, RENEW_AFTER, Refused};

const KEY_FOR_BOTH: Key = Key(6);

#[test]
fn a_forged_list_is_refused() {
    let (owner, mut ben) = owner_and_ben();
    for signer in [EVIL, LAPTOP, PHRASE] {
        let devices = [PHONE, LAPTOP, EVIL];
        refuses(
            &mut ben,
            owner.list(signer, 2, NOW, &devices),
            Refused::Invalid,
        );
    }
    let mut thief = owner;
    thief.recover(EVIL, EVIL, EVIL);
    refuses(
        &mut ben,
        thief.list(EVIL, 1, NOW, &[EVIL]),
        Refused::Invalid,
    );
    let other_account = Hand::create(EVIL, EVIL);
    refuses(
        &mut ben,
        other_account.list(EVIL, 9, NOW, &[EVIL]),
        Refused::Invalid,
    );
    assert_eq!(ben.devices(NOW), identities(&[PHONE, LAPTOP]));
}

#[test]
fn an_account_from_an_invite_cannot_be_exchanged() {
    let owner = Hand::create(PHRASE, PHONE);
    let mut thief = Hand::create(EVIL, EVIL);
    thief.account = owner.account.clone();
    for proof in [
        thief.list(EVIL, 1, NOW, &[EVIL]),
        Hand::create(EVIL, EVIL).list(EVIL, 1, NOW, &[EVIL]),
        Proof {
            terms: Vec::new(),
            ..owner.list(PHONE, 1, NOW, &[PHONE])
        },
    ] {
        let met = Account::meet(owner.account.clone(), proof, NOW, &Checker);
        assert_eq!(met, Err(Refused::Invalid));
    }
}

#[test]
fn an_old_list_does_not_bring_a_removed_device_back() {
    let (owner, mut ben) = owner_and_ben();
    let old = ben.proof().clone();
    let news = ben.learn(owner.list(PHONE, 2, NOW, &[PHONE]), NOW, &Checker);
    assert_eq!(news.unwrap().removed, identities(&[LAPTOP]));
    refuses(&mut ben, old, Refused::Old);
    assert_eq!(ben.devices(NOW), identities(&[PHONE]));
}

#[test]
fn a_stolen_laptop_cannot_change_the_list() {
    let (owner, mut ben) = owner_and_ben();
    for number in [1, 2, u64::MAX] {
        for at in [0, NOW - 1, NOW, u64::MAX] {
            let proof = owner.list(LAPTOP, number, at, &[LAPTOP]);
            refuses(&mut ben, proof, Refused::Invalid);
        }
    }
    let mut thief = owner;
    thief.recover(LAPTOP, EVIL_PHRASE, LAPTOP);
    refuses(
        &mut ben,
        thief.list(LAPTOP, 1, NOW, &[LAPTOP]),
        Refused::Invalid,
    );
}

#[test]
fn a_device_cannot_be_listed_without_its_consent() {
    let (owner, mut ben) = owner_and_ben();
    let mallory = Hand::create(EVIL, EVIL);
    let for_another_account = join(&owner.account, &LAPTOP);
    let own = join(&mallory.account, &EVIL);
    let mut someone_else = own.clone();
    someone_else.identity = for_another_account.identity;
    let mut other_key = join(&mallory.account, &Key(202));
    other_key.key = PHONE.public();
    for stolen in [for_another_account, someone_else, other_key] {
        let proof = mallory.list_of(EVIL, 1, NOW, vec![own.clone(), stolen]);
        let met = Account::meet(mallory.account.clone(), proof, NOW, &Checker);
        assert_eq!(met, Err(Refused::Invalid));
    }
    let evil_joined_elsewhere = join(&mallory.account, &EVIL);
    let phone = join(&owner.account, &PHONE);
    let proof = owner.list_of(PHONE, 2, NOW, vec![phone, evil_joined_elsewhere]);
    refuses(&mut ben, proof, Refused::Invalid);
}

#[test]
fn a_hidden_removal_ends_by_itself() {
    let (_, mut ben) = owner_and_ben();
    let known = ben.proof().clone();
    let last_day = NOW + LIST_COUNTS_FOR - 1;
    assert_eq!(ben.devices(last_day), identities(&[PHONE, LAPTOP]));
    // Showing the same list again does not make it newer.
    assert_eq!(ben.learn(known, last_day, &Checker), Err(Refused::Old));
    assert_eq!(ben.devices(last_day + 1), identities(&[PHONE]));
}

#[test]
fn a_false_date_does_not_make_a_list_count_longer() {
    let owner = Hand::create(PHRASE, PHONE);
    let ben = contact(&owner, owner.list(PHONE, 1, u64::MAX, &[PHONE, LAPTOP]));
    assert_eq!(ben.devices(NOW + LIST_COUNTS_FOR), identities(&[PHONE]));
}

#[test]
fn different_lists_for_different_people_block_the_chat() {
    let (owner, mut ben) = owner_and_ben();
    let shown_to_ben = owner.list(PHONE, 2, NOW, &[PHONE]);
    ben.learn(shown_to_ben, NOW, &Checker).unwrap();
    let shown_to_others = owner.list(PHONE, 2, NOW, &[PHONE, EVIL]);
    refuses(&mut ben, shown_to_others, Refused::Conflict);
    assert!(ben.is_blocked());
    assert_eq!(ben.devices(NOW), []);
    ben.unblock();
    assert_eq!(ben.devices(NOW), identities(&[PHONE]));
}

#[test]
fn a_list_needs_the_main_device_and_no_device_twice() {
    let (owner, mut ben) = owner_and_ben();
    let many: Vec<Key> = (10..15).map(Key).chain([PHONE]).collect();
    for devices in [
        &[LAPTOP][..],
        &[],
        &[PHONE, PHONE],
        &[PHONE, LAPTOP, LAPTOP],
        &many,
    ] {
        refuses(
            &mut ben,
            owner.list(PHONE, 2, NOW, devices),
            Refused::Invalid,
        );
    }
}

#[test]
fn bad_signatures_are_not_passed_on() {
    let (mut owner, mut ben) = owner_and_ben();
    let mut damaged = owner.list(PHONE, 2, NOW, &[PHONE]);
    damaged.terms = vec![term(&owner.account, 1, [PHRASE, PHONE], EVIL)];
    // Ben knows this term already, so the bad signature does not harm him. It must not reach others.
    ben.learn(damaged, NOW, &Checker).unwrap();
    let carol = Account::meet(owner.account.clone(), ben.proof().clone(), NOW, &Checker);
    assert!(carol.is_ok());
    owner.recover(PHRASE, PHRASE, LAPTOP);
    ben.learn(owner.list(LAPTOP, 1, NOW, &[LAPTOP]), NOW, &Checker)
        .unwrap();
    assert!(Account::meet(owner.account, ben.proof().clone(), NOW, &Checker).is_ok());
}

#[test]
fn every_changed_byte_is_noticed() {
    let (mut owner, ben) = owner_and_ben();
    owner.recover(PHRASE, NEW_PHRASE, LAPTOP);
    let good = owner.list(LAPTOP, 1, NOW, &[LAPTOP, PHONE]);
    let bytes = good.encode();
    assert_eq!(Proof::decode(&bytes), Ok(good));
    for position in (0..bytes.len()).step_by(STEP) {
        let mut changed = bytes.clone();
        changed[position] ^= 1;
        if let Ok(proof) = Proof::decode(&changed) {
            let met = Account::meet(owner.account.clone(), proof.clone(), NOW, &Checker);
            assert!(met.is_err(), "byte {position}");
            let mut ben = ben.clone();
            let learned = ben.learn(proof, NOW, &Checker);
            let harmless = ben.devices(NOW) == identities(&[LAPTOP, PHONE]);
            assert!(learned.is_err() || harmless, "byte {position}");
        }
        assert!(Proof::decode(&bytes[..position]).is_err());
    }
}

#[test]
fn half_of_a_stolen_device_is_not_enough() {
    let mallory = Hand::create(EVIL, EVIL);
    let held = Key(202);
    for (identity, key) in [(LAPTOP, held), (held, LAPTOP)] {
        let pretender = Pretender {
            identity,
            key,
            held,
        };
        let devices = vec![
            join(&mallory.account, &EVIL),
            join(&mallory.account, &pretender),
        ];
        let proof = mallory.list_of(EVIL, 1, NOW, devices);
        let met = Account::meet(mallory.account.clone(), proof, NOW, &Checker);
        assert_eq!(met, Err(Refused::Invalid));
    }
}

#[test]
fn a_list_from_before_a_recovery_does_not_count_after_it() {
    let (mut owner, mut ben) = owner_and_ben();
    let before = owner.list(PHONE, 9, NOW, &[PHONE, LAPTOP]).list;
    // The phrase is replaced, but the phone stays the main device.
    owner.recover(PHRASE, NEW_PHRASE, PHONE);
    let removed = owner.list(PHONE, 1, NOW, &[PHONE]);
    ben.learn(removed.clone(), NOW, &Checker).unwrap();
    let mixed = Proof {
        list: before,
        ..removed
    };
    refuses(&mut ben, mixed, Refused::Invalid);
}

/// Someone may use the same phrase and phone for two accounts.
#[test]
fn a_statement_about_one_account_does_not_count_for_another() {
    let mut first = Hand::create(PHRASE, PHONE);
    let mut second = Hand::create(NEW_PHRASE, PHONE);
    first.recover(PHRASE, KEY_FOR_BOTH, PHONE);
    second.recover(NEW_PHRASE, KEY_FOR_BOTH, PHONE);
    let ben = contact(&first, first.list(PHONE, 1, NOW, &[PHONE]));

    let phone = vec![join(&first.account, &PHONE)];
    let foreign_list = Proof {
        terms: first.terms.clone(),
        list: second.list_of(PHONE, 2, NOW, phone).list,
    };
    refuses(&mut ben.clone(), foreign_list, Refused::Invalid);

    second.recover(KEY_FOR_BOTH, KEY_FOR_BOTH, LAPTOP);
    first.terms.push(second.terms[2].clone());
    let foreign_term = first.list(LAPTOP, 1, NOW, &[LAPTOP]);
    refuses(&mut ben.clone(), foreign_term, Refused::Invalid);
}

#[test]
fn a_weekly_list_with_the_same_devices_is_no_news_and_never_blocks() {
    let (owner, mut ben) = owner_and_ben();
    let later = NOW + RENEW_AFTER;
    let renewed = owner.list(PHONE, 2, later, &[PHONE, LAPTOP]);
    let news = ben.learn(renewed.clone(), later, &Checker);
    assert_eq!(news, Ok(News::default()));
    assert!(!ben.is_blocked());
    assert_eq!(ben.known(), Known { term: 1, number: 2 });
    refuses(&mut ben, renewed, Refused::Old);
    assert!(!ben.is_blocked());
}

#[test]
fn only_a_signed_list_changes_what_is_known() {
    let (owner, mut ben) = owner_and_ben();
    assert_eq!(ben.known(), Known { term: 1, number: 1 });
    let mut forged = owner.list(PHONE, 9, NOW, &[PHONE, LAPTOP]);
    forged.list.issue.number = u64::MAX;
    refuses(&mut ben, forged, Refused::Invalid);
    assert_eq!(ben.known(), Known { term: 1, number: 1 });
    assert_eq!(ben.proof().known(), ben.known());
}

#[test]
fn a_list_that_is_not_renewed_says_so() {
    let (_, ben) = owner_and_ben();
    assert!(!ben.is_stale(NOW + LIST_COUNTS_FOR - 1));
    assert!(ben.is_stale(NOW + LIST_COUNTS_FOR));
    assert_eq!(ben.devices(NOW + LIST_COUNTS_FOR), identities(&[PHONE]));
}
