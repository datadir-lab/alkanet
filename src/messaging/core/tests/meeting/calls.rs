// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Calls in a chat, from the side of someone who should not get through (ADR-0069).

use crate::people::{ANA, BEN, EVE, Someone, ana_and_ben, body, from_ana, meet};
use alkanet_crypto_core::Identity;
use alkanet_envelope_core::{Body, Envelope};
use alkanet_messaging_core::{Client, CommandError, Phase};

/// An offer that Ana's device made, without sending it.
fn offer_from(ana: &mut Someone) -> Body {
    ana.client.allow_calls(BEN, true).expect("Ben is confirmed");
    ana.act(|client, moment| client.start_call(BEN, moment))
        .expect("calls with Ben are allowed");
    let sent = ana.exchange(Vec::new());
    ana.act(Client::hang_up).expect("nothing to send");
    body(&sent[0])
}

/// Both clocks show the same time. The usual exchange lets minutes pass, longer than a call rings.
fn sync(one: &mut Someone, other: &mut Someone) {
    let now = one.now.max(other.now);
    (one.now, other.now) = (now, now);
}

/// A few seconds pass, and these envelopes arrive. The mailbox must have had an envelope lately, so that it is
/// looked into often (ADR-0057).
fn hear(someone: &mut Someone, envelopes: Vec<Envelope>) -> Vec<Envelope> {
    someone.exchange_every(envelopes, 2_000, 3)
}

/// A text from `from` arrives at `to`, however long the mailbox waited. Its mailbox is quick for a while then.
fn wake(from: &mut Someone, to: &mut Someone, to_id: Identity) {
    from.write(to_id, "are you there?")
        .expect("they are a contact");
    let sent = from.exchange_every(Vec::new(), 1_000, 3);
    to.exchange_every(sent, 10_000, 40);
    sync(from, to);
}

/// An offer from Ana in Ben's mailbox, which Ben gets at the time that Ana wrote it.
fn offer_envelope(ana: &mut Someone, ben: &mut Someone, offer: Body) -> Envelope {
    sync(ana, ben);
    let at = ana.now;
    let envelope = from_ana(ana, offer);
    ben.now = at;
    envelope
}

fn phase(someone: &mut Someone) -> Option<Phase> {
    let call = someone.act(Client::current_call);
    call.map(|(_, phase)| phase)
}

#[test]
fn calls_with_a_contact_are_off_until_allowed() {
    let (mut ana, mut ben) = ana_and_ben();
    let offer = offer_from(&mut ana);
    let started = ben.act(|client, moment| client.start_call(ANA, moment));
    assert_eq!(started, Err(CommandError::NotPossible));
    let envelope = offer_envelope(&mut ana, &mut ben, offer.clone());
    hear(&mut ben, vec![envelope]);
    assert_eq!(phase(&mut ben), None, "Ben did not allow calls with Ana");
    ben.client.allow_calls(ANA, true).unwrap();
    let envelope = offer_envelope(&mut ana, &mut ben, offer);
    hear(&mut ben, vec![envelope]);
    assert_eq!(phase(&mut ben), Some(Phase::Ringing));
}

#[test]
fn someone_who_is_not_a_contact_cannot_ring() {
    let (mut ana, mut ben) = ana_and_ben();
    let offer = offer_from(&mut ana);
    let mut eve = Someone::new(EVE);
    let invite = ben.invite();
    eve.accept(&invite).unwrap();
    // Eve used Ben's invite, and Ben has not agreed.
    let hello = eve.exchange(Vec::new());
    ben.exchange(hello);
    assert_eq!(
        ben.client.allow_calls(EVE, true),
        Err(CommandError::Unconfirmed)
    );
    let mut forged = offer_envelope(&mut ana, &mut ben, offer);
    forged.sealed[..33].copy_from_slice(&EVE.0);
    hear(&mut ben, vec![forged]);
    assert_eq!(phase(&mut ben), None);
}

#[test]
fn ringing_and_declining_send_nothing_back() {
    let (mut ana, mut ben) = ana_and_ben();
    ben.client.allow_calls(ANA, true).unwrap();
    let offer = offer_from(&mut ana);
    let envelope = offer_envelope(&mut ana, &mut ben, offer);
    let sent = hear(&mut ben, vec![envelope]);
    assert!(
        sent.iter()
            .all(|envelope| !matches!(body(envelope), Body::Call(_)))
    );
    assert_eq!(phase(&mut ben), Some(Phase::Ringing));
    ben.act(Client::hang_up).unwrap();
    assert_eq!(phase(&mut ben), None);
    assert_eq!(hear(&mut ben, Vec::new()), []);
}

#[test]
fn an_old_offer_does_not_ring() {
    let (mut ana, mut ben) = ana_and_ben();
    ben.client.allow_calls(ANA, true).unwrap();
    let offer = offer_from(&mut ana);
    let envelope = offer_envelope(&mut ana, &mut ben, offer);
    ben.now += 298_500;
    hear(&mut ben, vec![envelope]);
    assert_eq!(phase(&mut ben), None);
}

#[test]
fn both_sides_hold_the_same_call_after_an_answer() {
    let (mut ana, mut ben) = ana_and_ben();
    ana.client.allow_calls(BEN, true).unwrap();
    ben.client.allow_calls(ANA, true).unwrap();
    wake(&mut ana, &mut ben, BEN);
    wake(&mut ben, &mut ana, ANA);
    ana.act(|client, moment| client.start_call(BEN, moment))
        .unwrap();
    let offer = hear(&mut ana, Vec::new());
    hear(&mut ben, offer);
    ben.act(Client::accept_call).unwrap();
    let answer = hear(&mut ben, Vec::new());
    hear(&mut ana, answer);
    let phases = (phase(&mut ana), phase(&mut ben));
    assert_eq!(phases, (Some(Phase::Running), Some(Phase::Running)));
    let ours = ana.client.running_call().unwrap();
    let theirs = ben.client.running_call().unwrap();
    assert_eq!(
        (ours.offer, ours.answer, ours.token),
        (theirs.offer, theirs.answer, theirs.token)
    );
    ana.act(Client::hang_up).unwrap();
    let hang_up = hear(&mut ana, Vec::new());
    hear(&mut ben, hang_up);
    assert_eq!(phase(&mut ben), None);
}

#[test]
fn the_switch_for_calls_is_saved() {
    let (mut ana, _) = ana_and_ben();
    let mut eve = Someone::new(EVE);
    meet(&mut ana, &mut eve, ANA);
    ana.client.allow_calls(BEN, true).unwrap();
    ana.restart(|_| ());
    assert!(ana.client.contacts()[&BEN].calls);
    assert!(!ana.client.contacts()[&EVE].calls);
}
