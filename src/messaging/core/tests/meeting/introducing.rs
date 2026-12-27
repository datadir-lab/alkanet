// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Eve knows Ana and Ben, and introduces them. She may lie. See ADR-0037.

use crate::people::*;
use alkanet_crypto_core::Identity;
use alkanet_envelope_core::{Body, Envelope};
use alkanet_messaging_core::{Check, CommandError, Compared, Names, Standing, Suggestion, Way};

const NAMES: Names<'_> = Names {
    theirs: "From Eve",
    ours: "",
};

/// Ana and Ben are contacts of Eve, but do not know each other.
fn strangers_with_a_friend() -> (Someone, Someone, Someone) {
    let (mut ana, mut ben, mut eve) = (Someone::new(ANA), Someone::new(BEN), Someone::new(EVE));
    meet(&mut ana, &mut eve, ANA);
    meet(&mut ben, &mut eve, BEN);
    (ana, ben, eve)
}

fn introduce(eve: &mut Someone) -> Vec<Envelope> {
    let pair = [(ANA, "Ana of the garden"), (BEN, "Ben of the choir")];
    eve.act(|client, moment| client.introduce(pair, moment))
        .expect("both are contacts");
    eve.exchange(Vec::new())
}

fn suggestions(someone: &Someone) -> &[Suggestion] {
    &someone.client.contacts()[&EVE].suggestions
}

fn agree(someone: &mut Someone) -> Result<Option<Identity>, CommandError> {
    let number = suggestions(someone)[0].number;
    someone.act(|client, moment| client.meet((EVE, number), NAMES, moment))
}

/// Ana was asked and agreed. Returns what Eve gets.
fn ana_agreed(ana: &mut Someone, eve: &mut Someone) -> Vec<Envelope> {
    ana.exchange(introduce(eve));
    assert_eq!(agree(ana), Ok(None));
    ana.exchange(Vec::new())
}

#[test]
fn two_people_meet_if_both_agree() {
    let (mut ana, mut ben, mut eve) = strangers_with_a_friend();
    let sent = introduce(&mut eve);
    assert_eq!(sent.len(), 1, "Ben is not asked before Ana agreed");
    ana.exchange(sent);
    assert_eq!(suggestions(&ana)[0].name, "Ben of the choir");
    ana.restart(|_| ());
    eve.restart(|_| ());
    assert_eq!(agree(&mut ana), Ok(None));
    assert_eq!(suggestions(&ana), []);
    ben.exchange(eve.exchange(ana.exchange(Vec::new())));
    ben.restart(|_| ());
    assert_eq!(suggestions(&ben)[0].name, "Ana of the garden");
    assert_eq!(ben.standing(ANA), None, "Ben has not agreed yet");

    assert_eq!(agree(&mut ben), Ok(Some(ANA)));
    ana.restart(|_| ());
    ana.exchange(ben.exchange(Vec::new()));
    assert_eq!(ana.standing(BEN), Some(Standing::Requested));
    ana.allow(BEN).unwrap();
    ben.exchange(ana.exchange(Vec::new()));
    knows_through_eve(&mut ana, BEN);
    knows_through_eve(&mut ben, ANA);
}

fn knows_through_eve(someone: &mut Someone, other: Identity) {
    assert_eq!(someone.standing(other), Some(Standing::Confirmed));
    someone.restart(|_| ());
    let contact = &someone.client.contacts()[&other];
    assert_eq!(contact.introduced_by, Some(EVE));
    assert_eq!(contact.check, None, "it is no check");
    assert_eq!(contact.name, "From Eve");
}

/// Eve keeps the invite of Ana for a second account, and gives Ben an invite of a third one.
#[test]
fn a_dishonest_friend_is_found_by_comparing() {
    let (mut ana, mut ben, mut eve) = strangers_with_a_friend();
    let (like_ben, like_ana) = (Identity([5; 33]), Identity([6; 33]));
    let mut to_ana = Someone::new(like_ben);
    let mut to_ben = Someone::new(like_ana);

    let agreed = ana_agreed(&mut ana, &mut eve);
    let Body::Agree { number, invite } = body(&agreed[0]) else {
        panic!("Ana agreed");
    };
    let invite = alkanet_identity_core::Invite::from_text(&invite).unwrap();
    to_ana.accept(&invite).unwrap();
    ana.exchange(to_ana.exchange(Vec::new()));
    ana.allow(like_ben).unwrap();

    eve.write(BEN, "anything").unwrap();
    let envelope = eve.exchange(Vec::new()).remove(0);
    let false_suggestion = Body::Suggest {
        number,
        name: "Ana of the garden".to_owned(),
        invite: to_ben.invite().to_text(),
    };
    ben.exchange(vec![forge(&envelope, EVE, &envelope, false_suggestion)]);
    assert_eq!(agree(&mut ben), Ok(Some(like_ana)));
    to_ben.exchange(ben.exchange(Vec::new()));
    to_ben.allow(BEN).unwrap();
    ben.exchange(to_ben.exchange(Vec::new()));

    let check = Check {
        way: Way::Together,
        at: 9,
    };
    let codes = [&ana, &ben].map(|someone| someone.client.code().unwrap());
    for (someone, with, code) in [
        (&mut ana, like_ben, &codes[1]),
        (&mut ben, like_ana, &codes[0]),
    ] {
        let contact = &someone.client.contacts()[&with];
        assert_eq!(contact.introduced_by, Some(EVE), "it says whom to doubt");
        assert_eq!(contact.check, None);
        let compared = someone.client.compare(with, code, check);
        assert_eq!(compared, Ok(Compared::Different));
    }
}

/// Eve would vouch for someone whom she never met.
#[test]
fn nobody_can_send_someone_else_to_an_introduction() {
    let (mut ana, mut ben, mut eve) = strangers_with_a_friend();
    let agreed = ana_agreed(&mut ana, &mut eve);
    let Body::Agree { number, .. } = body(&agreed[0]) else {
        panic!("Ana agreed");
    };
    let own = ana.invite();
    let other = Someone::new(Identity([5; 33])).invite();
    let mixed = alkanet_identity_core::Invite {
        account: other.account.clone(),
        ..own
    };
    for invite in [other.to_text(), mixed.to_text(), "nonsense".to_owned()] {
        ana.write(EVE, "anything").unwrap();
        let envelope = ana.exchange(Vec::new()).remove(0);
        let forged = forge(&envelope, ANA, &envelope, Body::Agree { number, invite });
        assert_eq!(eve.exchange(vec![forged]), []);
    }
    ben.exchange(eve.exchange(agreed));
    assert_eq!(suggestions(&ben).len(), 1, "the right one still counts");
}

#[test]
fn an_agreement_counts_once_and_only_from_who_was_asked() {
    let (mut ana, mut ben, mut eve) = strangers_with_a_friend();
    let agreed = ana_agreed(&mut ana, &mut eve);
    let Body::Agree { number, .. } = body(&agreed[0]) else {
        panic!("Ana agreed");
    };
    ben.write(EVE, "anything").unwrap();
    let envelope = ben.exchange(Vec::new()).remove(0);
    let invite = ben.invite().to_text();
    let from_ben = forge(&envelope, BEN, &envelope, Body::Agree { number, invite });
    assert_eq!(eve.exchange(vec![from_ben]), []);

    assert_eq!(eve.exchange(agreed.clone()).len(), 1);
    ana.write(EVE, "anything").unwrap();
    let again = ana.exchange(Vec::new()).remove(0);
    let again = forge(&again, ANA, &again, body(&agreed[0]));
    assert_eq!(eve.exchange(vec![again]), []);
}

#[test]
fn suggestions_cannot_fill_the_screen_or_come_from_strangers() {
    let (mut ana, _, mut eve) = strangers_with_a_friend();
    for _ in 0..9 {
        ana.exchange(introduce(&mut eve));
    }
    assert_eq!(suggestions(&ana).len(), 4);
    let number = suggestions(&ana)[0].number;
    ana.client.ignore(EVE, number);
    assert_eq!(suggestions(&ana).len(), 3);
    assert_eq!(ana.exchange(Vec::new()), [], "nobody is told");

    let unknown = Identity([7; 33]);
    let mut stranger = Someone::new(unknown);
    stranger.accept(&eve.invite()).unwrap();
    eve.exchange(stranger.exchange(Vec::new()));
    let pair = [(unknown, "Ben"), (ANA, "Ana")];
    let result = eve.act(|client, moment| client.introduce(pair, moment));
    assert_eq!(result, Err(CommandError::NotAllowed));
    let same = [(ANA, "Ana"), (ANA, "Ana")];
    let result = eve.act(|client, moment| client.introduce(same, moment));
    assert_eq!(result, Err(CommandError::AlreadyKnown));
}
