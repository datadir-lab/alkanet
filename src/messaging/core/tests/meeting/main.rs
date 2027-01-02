// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Attacks at the start of a chat, by someone who can pretend to be any device. See ADR-0025.

mod attachments;
mod blocked;
mod board;
mod calls;
mod checking;
mod copied;
mod deleting;
mod devices;
mod early_notes;
mod fading;
mod forwarding;
mod introducing;
mod labels;
mod lists;
mod memory;
mod notes;
mod once;
mod own_copies;
mod own_notes;
mod own_parts;
mod parts;
mod people;
#[path = "../plain/mod.rs"]
mod plain;
mod portraits;
mod pretending;
mod public;
mod reading;
mod receipts;
mod repeating;
mod saved;
mod settings;
mod strangers;
mod syncing;
mod takedown;
mod telling;

use crate::people::*;
use crate::plain::Counter;
use alkanet_envelope_core::Body;
use alkanet_identity_core::Introduction;
use alkanet_messaging_core::{Check, CommandError, Standing, Way};

#[test]
fn both_know_who_the_other_is_after_meeting() {
    let (ana, ben) = ana_and_ben();
    assert_eq!(ana.standing(BEN), Some(Standing::Confirmed));
    assert_eq!(ben.standing(ANA), Some(Standing::Confirmed));
    let account = |of: &Someone| of.stolen().1.account().cloned();
    assert_eq!(ana.account_of(BEN), account(&ben));
    assert_eq!(ben.account_of(ANA), account(&ana));
}

#[test]
fn there_is_nothing_to_compare_before_the_other_side_answers() {
    let (mut ana, mut ben) = (Someone::new(ANA), Someone::new(BEN));
    let invite = ana.invite();
    ben.accept(&invite).unwrap();
    let compared = ben.client.compare(
        ANA,
        "",
        Check {
            way: Way::Call,
            at: 1,
        },
    );
    assert_eq!(compared, Err(CommandError::Unconfirmed));
    assert_eq!(ben.standing(ANA), Some(Standing::Unconfirmed));
}

/// Eve changes the keys in the invite, and passes on both true accounts. She can pretend to be both devices,
/// so without signed keys comparing codes would show nothing.
#[test]
fn someone_in_between_is_noticed_even_if_curve25519_is_broken() {
    let (mut ana, mut ben, mut eve) = (Someone::new(ANA), Someone::new(BEN), Someone::new(EVE));
    let real = ana.invite();
    let mut changed = real.clone();
    changed.keys = eve.invite().keys;
    changed.keys[..33].copy_from_slice(&ANA.0);
    ben.accept(&changed).unwrap();

    let hello = ben.exchange(Vec::new());
    let answer = ana.exchange(hello);
    assert_eq!(ana.client.contacts().len(), 0, "Ben signed other keys");
    assert_eq!(answer, []);

    // Eve uses the invite herself, to get something that Ana signed.
    let (mut ana, mut eve) = (Someone::new(ANA), Someone::new(EVE));
    let real = ana.invite();
    eve.accept(&real).unwrap();
    ana.exchange(eve.exchange(Vec::new()));
    ana.allow(EVE).unwrap();
    let signed_by_ana = ana.exchange(Vec::new());
    let Body::Account(account) = body(&signed_by_ana[0]) else {
        panic!("Ana shows her account");
    };
    let mut ben = Someone::new(BEN);
    ben.accept(&changed).unwrap();
    let to_ben = answer_address(&ben.exchange(Vec::new())[0]);
    let forged = forge(&signed_by_ana[0], ANA, &to_ben, Body::Account(account));
    ben.exchange(vec![forged]);
    assert_eq!(ben.standing(ANA), Some(Standing::Unconfirmed));
    assert_eq!(ben.client.contacts()[&ANA].unreadable, 1);
}

#[test]
fn another_account_than_the_invited_one_is_refused() {
    let (mut ana, mut ben) = (Someone::new(ANA), Someone::new(BEN));
    let invite = ana.invite();
    ben.accept(&invite).unwrap();
    let hello = ben.exchange(Vec::new());
    let (key, proof) = Someone::new(EVE).stolen();
    let me = ben.invite().account;
    let shown = Introduction::sign(proof, &me, &invite.keys, &key, &mut Counter(0));
    let forged = Body::Account(shown.encode());
    ben.exchange(vec![forge(
        &hello[0],
        ANA,
        &answer_address(&hello[0]),
        forged,
    )]);
    assert_eq!(ben.standing(ANA), Some(Standing::Unconfirmed));
}

#[test]
fn an_invite_belongs_to_the_first_person_who_uses_it() {
    let (mut ana, mut ben, mut eve) = (Someone::new(ANA), Someone::new(BEN), Someone::new(EVE));
    let invite = ana.invite();
    ben.accept(&invite).unwrap();
    eve.accept(&invite).unwrap();
    ana.exchange(ben.exchange(Vec::new()));
    ana.exchange(eve.exchange(Vec::new()));
    assert_eq!(ana.standing(BEN), Some(Standing::Requested));
    assert_eq!(ana.standing(EVE), None);
    ana.allow(BEN).unwrap();
    ana.exchange(eve.exchange(Vec::new()));
    assert_eq!(ana.standing(BEN), Some(Standing::Confirmed));
    assert_eq!(ana.standing(EVE), None);
}

/// Two contacts with one account would look like two people.
#[test]
fn one_account_is_one_contact_and_never_ourselves() {
    let (mut ana, mut ben) = ana_and_ben();
    let own = ben.invite();
    assert_eq!(ben.accept(&own), Err(CommandError::AlreadyKnown));
    let mut other_device = ana.invite();
    other_device.keys[..33].copy_from_slice(&EVE.0);
    let accepted = ben.accept(&other_device);
    assert_eq!(accepted, Err(CommandError::AlreadyKnown));
}
