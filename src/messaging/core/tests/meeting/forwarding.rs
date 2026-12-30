// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Passing messages on. See ADR-0047.

use crate::people::{ANA, BEN, EVE, Someone, body, meet};
use alkanet_crypto_core::Identity;
use alkanet_envelope_core::{Body, Envelope, EventId, Life, Media};
use alkanet_messaging_core::{CommandError, Message};

/// Ben knows Ana and Eve, who do not know each other.
fn three() -> (Someone, Someone, Someone) {
    let [mut ana, mut ben, mut eve] = [ANA, BEN, EVE].map(Someone::new);
    meet(&mut ana, &mut ben, ANA);
    meet(&mut eve, &mut ben, EVE);
    (ana, ben, eve)
}

fn last(of: &Someone, with: Identity) -> &Message {
    let chat = &of.client.contacts()[&with];
    chat.messages.last().expect("there is one")
}

fn forward(
    who: &mut Someone,
    from: (Identity, EventId),
    to: &[Identity],
) -> Result<(), CommandError> {
    let bytes = who.bytes(from.0, from.1);
    who.act(|client, moment| client.forward(from, to, bytes.as_deref(), moment))
}

/// Ana writes to Ben.
fn receive(ana: &mut Someone, ben: &mut Someone, text: &str) -> EventId {
    let id = ana.write(BEN, text).expect("they are contacts");
    let sent = ana.exchange(Vec::new());
    ben.exchange(sent);
    id
}

fn holds(events: &[Envelope], what: &[u8]) -> bool {
    let mut events = events.iter();
    events.any(|one| one.sealed.windows(what.len()).any(|part| part == what))
}

/// Otherwise forwarding would tell people whom we know.
#[test]
fn nobody_learns_from_whom_it_is() {
    let (mut ana, mut ben, mut eve) = three();
    let id = receive(&mut ana, &mut ben, "the bridge is closed");
    ben.now += 3_600_000;
    forward(&mut ben, (ANA, id), &[EVE]).unwrap();
    let sent = ben.exchange(Vec::new());
    assert!(!holds(&sent, &ANA.0) && !holds(&sent, &id.0));
    let written = last(&ben, ANA).at;
    assert!(!holds(&sent, &written.to_be_bytes()) && !holds(&sent, &written.to_le_bytes()));
    eve.exchange(sent);
    let arrived = last(&eve, BEN);
    assert_eq!(arrived.text, "the bridge is closed");
    assert!(arrived.is_forwarded() && arrived.id != id);
    assert!(last(&ben, EVE).is_forwarded());
    for (who, with) in [(&mut ben, EVE), (&mut eve, BEN)] {
        who.restart(|_| ());
        assert!(last(who, with).is_forwarded());
    }
}

#[test]
fn an_answer_is_forwarded_without_what_it_answers() {
    let (mut ana, mut ben, _) = three();
    let first = receive(&mut ana, &mut ben, "when?");
    ben.act(|client, moment| client.reply(ANA, first, "at six", moment))
        .unwrap();
    ben.exchange(Vec::new());
    let answer = last(&ben, ANA).id;
    forward(&mut ben, (ANA, answer), &[EVE]).unwrap();
    let sent = ben.exchange(Vec::new());
    assert!(!holds(&sent, &first.0));
    // We wrote it ourselves, so it is a message like any other.
    assert!(
        sent.iter()
            .any(|one| body(one) == Body::Text("at six".to_owned()))
    );
    assert!(!last(&ben, EVE).is_forwarded());
}

#[test]
fn pictures_are_forwarded_and_stay_marked() {
    let (mut ana, mut ben, mut eve) = three();
    let id = ana.act(|client, moment| client.attach(BEN, Media::Picture, &vec![7; 70_000], moment));
    let sent = ana.exchange(Vec::new());
    ben.exchange(sent);
    forward(&mut ben, (ANA, id.unwrap()), &[EVE]).unwrap();
    let sent = ben.exchange(Vec::new());
    eve.exchange(sent);
    let arrived = last(&eve, BEN).clone();
    assert!(arrived.is_forwarded());
    assert_eq!(eve.bytes(BEN, arrived.id), Some(vec![7; 70_000]));
    // Forwarding our copy again does not make it ours.
    let ours = last(&ben, EVE).id;
    forward(&mut ben, (EVE, ours), &[ANA]).unwrap();
    assert!(last(&ben, ANA).is_forwarded());
}

/// The copy would stay after the time that its author chose.
#[test]
fn what_should_not_stay_is_not_forwarded() {
    let (mut ana, mut ben, _) = three();
    let once = ana.act(|client, moment| client.attach_once(BEN, Media::Picture, &[7; 9], moment));
    ana.act(|client, moment| client.set_life(BEN, Some(Life::Day), moment))
        .unwrap();
    let brief = receive(&mut ana, &mut ben, "only for a day");
    for of in [once.unwrap(), brief] {
        assert_eq!(
            forward(&mut ben, (ANA, of), &[EVE]),
            Err(CommandError::NotPossible)
        );
    }
    assert_eq!(ben.client.contacts()[&EVE].messages, []);
    // It is our own, so it is up to us.
    let ours = ben.write(ANA, "mine").unwrap();
    assert_eq!(forward(&mut ben, (ANA, ours), &[EVE]), Ok(()));
}

#[test]
fn either_everyone_gets_it_or_nobody() {
    let (mut ana, mut ben, _) = three();
    let id = receive(&mut ana, &mut ben, "hello");
    let stranger = Identity([9; 33]);
    let refused = forward(&mut ben, (ANA, id), &[EVE, stranger]);
    assert_eq!(refused, Err(CommandError::UnknownContact));
    for wrong in [&[][..], &[EVE; 6]] {
        assert_eq!(
            forward(&mut ben, (ANA, id), wrong),
            Err(CommandError::NotPossible)
        );
    }
    let mut other = Someone::new(stranger);
    let invite = ben.invite();
    other.accept(&invite).unwrap();
    let hello = other.exchange(Vec::new());
    ben.exchange(hello);
    let refused = forward(&mut ben, (ANA, id), &[EVE, stranger]);
    assert_eq!(
        refused,
        Err(CommandError::NotAllowed),
        "we have not agreed to them"
    );
    assert_eq!(ben.client.contacts()[&EVE].messages, []);
    assert_eq!(ben.exchange(Vec::new()), []);
}

/// Otherwise we could put words into the mouth of someone else.
#[test]
fn forwarded_words_cannot_be_changed() {
    let (mut ana, mut ben, mut eve) = three();
    let id = receive(&mut ana, &mut ben, "I agree");
    forward(&mut ben, (ANA, id), &[EVE]).unwrap();
    let sent = ben.exchange(Vec::new());
    eve.exchange(sent.clone());
    let passed = last(&ben, EVE).id;
    let changed = ben.act(|client, moment| client.change(EVE, passed, "I disagree", moment));
    assert_eq!(changed, Err(CommandError::NotPossible));
    // An app that ignores this.
    let what = alkanet_envelope_core::About::Change("I disagree".to_owned());
    ben.write(EVE, "x").unwrap();
    let sent = ben.exchange(Vec::new());
    let forged = crate::people::forge(&sent[0], BEN, &sent[0], Body::About { of: passed, what });
    eve.exchange(vec![forged]);
    assert_eq!(last(&eve, BEN).text, "I agree");
}

/// After a restart, only the store has its bytes. See ADR-0054.
#[test]
fn a_picture_is_forwarded_after_a_restart() {
    let (mut ana, mut ben, mut eve) = three();
    let id = ana.act(|client, moment| client.attach(BEN, Media::Picture, &vec![8; 70_000], moment));
    ben.exchange(ana.exchange(Vec::new()));
    ben.restart(|_| ());
    assert_eq!(ben.client.unsaved_bytes(), 0);
    let id = id.unwrap();
    let missing = ben.act(|client, moment| client.forward((ANA, id), &[EVE], None, moment));
    assert_eq!(
        missing,
        Err(CommandError::NotPossible),
        "it needs its bytes"
    );
    let wrong = ben.act(|client, moment| client.forward((ANA, id), &[EVE], Some(&[8; 9]), moment));
    assert_eq!(wrong, Err(CommandError::NotPossible), "they must fit");
    forward(&mut ben, (ANA, id), &[EVE]).unwrap();
    eve.exchange(ben.exchange(Vec::new()));
    let arrived = last(&eve, BEN).id;
    assert_eq!(eve.bytes(BEN, arrived), Some(vec![8; 70_000]));
}
