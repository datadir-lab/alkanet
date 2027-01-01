// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What cannot be done with updates, and from whom none are taken. See ADR-0062.

use super::{deliver, four, posted, shown};
use crate::people::{ANA, Someone, body, from_ana, meet};
use alkanet_crypto_core::Identity;
use alkanet_envelope_core::{About, Body, Envelope};
use alkanet_messaging_core::{CommandError, MAX_CHOSEN};

/// Nobody can keep an update by passing it on, answering, reacting or changing it.
#[test]
fn an_update_cannot_be_forwarded_answered_reacted_to_or_changed() {
    let [mut ana, mut ben, mut eve, mut dan] = four();
    let update = posted(&mut ana);
    deliver(&mut ana, &mut [&mut ben, &mut eve, &mut dan]);
    let copy = shown(&ben)[0].place.1;
    let refused = Err(CommandError::NotPossible);
    assert_eq!(
        ben.act(|client, moment| client.reply(ANA, copy, "nice", moment))
            .map(|_| ()),
        refused
    );
    assert_eq!(
        ben.act(|client, moment| client.react(ANA, copy, "👍", moment)),
        refused
    );
    let forwarded = ben.act(|client, moment| client.forward((ANA, copy), &[ANA], None, moment));
    assert_eq!(forwarded, refused);
    let ours = shown(&ana)[0].place;
    assert_eq!(
        ana.act(|client, moment| client.change(ours.0, ours.1, "blue", moment)),
        refused
    );
    assert_eq!(
        ana.act(|client, moment| client.take_back(ours.0, ours.1, moment)),
        refused
    );
    assert_eq!(
        ana.act(|client, moment| client.reply(ours.0, ours.1, "x", moment))
            .map(|_| ()),
        refused
    );
    assert_eq!(shown(&ana)[0].id, update);
}

/// What a contact says about an update changes nothing: it can only be taken back.
#[test]
fn a_forged_change_or_reaction_to_an_update_changes_nothing() {
    let [mut ana, mut ben, mut eve, mut dan] = four();
    posted(&mut ana);
    deliver(&mut ana, &mut [&mut ben, &mut eve, &mut dan]);
    let copy = shown(&ben)[0].place.1;
    for what in [
        About::Change("forged".to_owned()),
        About::Reaction("👍".to_owned()),
    ] {
        let forged = from_ana(&mut ana, Body::About { of: copy, what });
        ben.exchange(vec![forged]);
    }
    assert_eq!(shown(&ben)[0].text, "tomatoes are red at last");
}

/// Someone we have not accepted cannot be chosen, and what they send as an update is dropped.
#[test]
fn whoever_was_not_accepted_cannot_get_or_send_updates() {
    let [mut ana, ..] = four();
    let mut cara = Someone::new(Identity([9; 33]));
    let invite = ana.invite();
    let cara_id = Identity([9; 33]);
    assert_eq!(cara.accept(&invite), Ok(ANA));
    ana.exchange(cara.exchange(Vec::new()));
    assert_eq!(
        ana.client.choose(cara_id, true),
        Err(CommandError::NotAllowed)
    );
    assert_eq!(cara.client.choose(ANA, true), Ok(()));
    cara.act(|client, moment| client.post("let me in", moment))
        .unwrap();
    ana.exchange(cara.exchange(Vec::new()));
    assert_eq!(shown(&ana), []);
}

#[test]
fn more_than_the_most_chosen_is_refused() {
    let mut ana = Someone::new(ANA);
    for number in 0..=MAX_CHOSEN {
        let id = Identity([u8::try_from(number + 20).unwrap(); 33]);
        meet(&mut ana, &mut Someone::new(id), ANA);
        let chosen = ana.client.choose(id, true);
        let expected = if number < MAX_CHOSEN {
            Ok(())
        } else {
            Err(CommandError::TooMany)
        };
        assert_eq!(chosen, expected);
    }
    assert_eq!(ana.client.chosen().len(), MAX_CHOSEN);
}

/// Hiding is local: none of their updates is shown, and nothing goes back to them.
#[test]
fn hiding_a_contact_shows_none_of_theirs_and_tells_them_nothing() {
    let [mut ana, mut ben, mut eve, _] = four();
    assert_eq!(ben.client.hide_updates(ANA, true), Ok(()));
    posted(&mut ana);
    let sent = ana.exchange(Vec::new());
    let from_ben = everything_sent(&mut ben, sent.clone());
    let from_eve = everything_sent(&mut eve, sent);
    assert_eq!(shown(&ben), []);
    assert_eq!(from_ben, [], "nothing goes back to them");
    assert_eq!(shown(&eve).len(), 1);
    assert!(
        from_eve
            .iter()
            .any(|one| matches!(body(one), Body::Delivered(_)))
    );
}

/// What someone sends while they receive these envelopes, and for a while after.
fn everything_sent(who: &mut Someone, incoming: Vec<Envelope>) -> Vec<Envelope> {
    let mut sent = who.exchange(incoming);
    let _ = shown(who);
    sent.extend(who.exchange(Vec::new()));
    sent
}

/// Looking at an update sends nothing. Only "delivered" goes back, as for messages, if that is allowed.
#[test]
fn looking_at_an_update_sends_nothing() {
    let [mut ana, mut ben, mut eve, _] = four();
    assert_eq!(ben.client.set_receipts(ANA, false), Ok(()));
    posted(&mut ana);
    let sent = ana.exchange(Vec::new());
    let mut from_ben = ben.exchange(sent.clone());
    assert_eq!(shown(&ben).len(), 1);
    assert_eq!(ben.client.mark_read(ANA), Ok(()));
    from_ben.extend(ben.exchange(Vec::new()));
    assert_eq!(from_ben, [], "neither seen nor delivered");
    let from_eve = everything_sent(&mut eve, sent);
    assert_ne!(from_eve, []);
    assert!(
        from_eve
            .iter()
            .all(|one| matches!(body(one), Body::Delivered(_)))
    );
}

/// A chosen contact whose account turns out to be blocked gets nothing, and is not counted as getting updates.
#[test]
fn a_chosen_contact_who_is_blocked_later_is_not_counted() {
    let (mut ana, mut ben) = crate::people::ana_and_ben();
    assert_eq!(ben.client.choose(ANA, true), Ok(()));
    assert_eq!(ben.client.chosen(), [ANA]);
    let bad = crate::blocked::contradiction(&mut ana);
    ben.exchange(vec![bad]);
    assert_eq!(ben.client.chosen(), []);
    let posted = ben.act(|client, moment| client.post("anyone?", moment));
    assert_eq!(posted, Err(CommandError::NobodyChosen));
    assert_eq!(ben.client.choose(ANA, false), Ok(()));
}
