// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Who learns our name, and what others can do by changing theirs. See ADR-0036.

use crate::people::*;
use alkanet_messaging_core::{CommandError, Doubt};

/// Ana knows Ben, and Eve calls herself something.
fn ana_ben_and_eve() -> (Someone, Someone, Someone) {
    let (mut ana, ben) = ana_and_ben();
    let mut eve = Someone::new(EVE);
    meet(&mut ana, &mut eve, ANA);
    (ana, ben, eve)
}

fn told(someone: &Someone, with: alkanet_crypto_core::Identity) -> Option<&str> {
    someone.client.contacts()[&with].told.as_deref()
}

fn claimed(someone: &Someone, by: alkanet_crypto_core::Identity) -> &str {
    &someone.client.contacts()[&by].claimed
}

#[test]
fn a_new_own_name_is_told_only_to_whom_we_choose() {
    let (mut ana, mut ben, mut eve) = ana_ben_and_eve();
    ana.client.rename("Ana at the garden");
    let sent = ana.exchange(Vec::new());
    assert_eq!(sent, [], "a new name is told to nobody by itself");

    ana.act(|client, moment| client.tell_name(BEN, "Ana at the garden", moment))
        .unwrap();
    let sent = ana.exchange(Vec::new());
    assert_eq!(sent.len(), 1);
    ben.exchange(sent.clone());
    eve.exchange(sent);
    assert_eq!(claimed(&ben, ANA), "Ana at the garden");
    assert_eq!(claimed(&eve, ANA), "");
}

#[test]
fn we_can_see_who_knows_which_name() {
    let (mut ana, mut ben, _) = ana_ben_and_eve();
    assert_eq!((told(&ana, BEN), told(&ana, EVE)), (Some(""), Some("")));
    ana.act(|client, moment| client.tell_name(BEN, "Ana", moment))
        .unwrap();
    ana.restart(|_| ());
    assert_eq!((told(&ana, BEN), told(&ana, EVE)), (Some("Ana"), Some("")));

    ben.exchange(ana.exchange(Vec::new()));
    ana.act(|client, moment| client.tell_name(BEN, "", moment))
        .unwrap();
    ben.exchange(ana.exchange(Vec::new()));
    assert_eq!((told(&ana, BEN), claimed(&ben, ANA)), (Some(""), ""));

    let mut cem = Someone::new(alkanet_crypto_core::Identity([4; 33]));
    cem.accept_as(&ana.invite(), "Cem").unwrap();
    assert_eq!(told(&cem, ANA), Some("Cem"), "the invite told it");
}

#[test]
fn a_stranger_cannot_be_told_our_name() {
    let (mut ana, mut eve) = (Someone::new(ANA), Someone::new(EVE));
    eve.accept(&ana.invite()).unwrap();
    ana.exchange(eve.exchange(Vec::new()));
    let result = ana.act(|client, moment| client.tell_name(EVE, "Ana", moment));
    assert_eq!(result, Err(CommandError::NotAllowed));
    assert_eq!(told(&ana, EVE), Some(""));
}

/// Eve waits until she is a contact, and then takes Ben's name.
#[test]
fn a_contact_who_takes_the_name_of_another_is_pointed_out() {
    let (mut ana, _, mut eve) = ana_ben_and_eve();
    let name = |ana: &Someone, with| ana.client.contacts()[&with].name.clone();
    let before = name(&ana, EVE);
    let copied = format!("\u{202e}{}\n", name(&ana, BEN));
    eve.act(|client, moment| client.tell_name(ANA, &copied, moment))
        .unwrap();
    ana.exchange(eve.exchange(Vec::new()));
    assert_eq!(name(&ana, EVE), before, "our name for her stays");
    assert_eq!(
        claimed(&ana, EVE),
        name(&ana, BEN),
        "without hidden characters"
    );
    let doubts = ana.client.doubts();
    assert!(doubts[&EVE].contains(&Doubt::Resembles(name(&ana, BEN))));
}

/// Messages in private mode wait for a random time, so a later one can arrive first.
#[test]
fn a_name_that_was_taken_back_does_not_return_with_a_late_message() {
    let (mut ana, mut ben, _) = ana_ben_and_eve();
    let mut sent = Vec::new();
    for name in ["Ana", ""] {
        ana.act(|client, moment| client.tell_name(BEN, name, moment))
            .unwrap();
        sent.push(ana.exchange(Vec::new()));
    }
    ben.exchange(sent.pop().unwrap());
    ben.restart(|_| ());
    ben.exchange(sent.pop().unwrap());
    assert_eq!(claimed(&ben, ANA), "");

    ana.act(|client, moment| client.tell_name(BEN, "Ana K.", moment))
        .unwrap();
    ben.exchange(ana.exchange(Vec::new()));
    assert_eq!(claimed(&ben, ANA), "Ana K.", "newer ones still count");
}
