// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Updates for chosen contacts, which stay one day, from the side of whoever wants to learn more. See ADR-0066.

mod devices;
mod ending;
mod refusing;

use crate::people::{ANA, BEN, EVE, Someone, body, event_bytes, meet};
use alkanet_crypto_core::Identity;
use alkanet_envelope_core::{Body, Envelope, Event, EventId};
use alkanet_messaging_core::{CommandError, Update};

pub const DAN: Identity = Identity([4; 33]);
pub const DAY: u64 = 24 * 3_600_000;

/// Ana knows Ben, Eve and Dan, who do not know each other.
pub fn four() -> [Someone; 4] {
    let [mut ana, mut ben, mut eve, mut dan] = [ANA, BEN, EVE, DAN].map(Someone::new);
    for guest in [&mut ben, &mut eve, &mut dan] {
        meet(&mut ana, guest, ANA);
    }
    [ana, ben, eve, dan]
}

/// Ana chooses Ben and Eve, and posts a text.
pub fn posted(ana: &mut Someone) -> EventId {
    for with in [BEN, EVE] {
        assert_eq!(ana.client.choose(with, true), Ok(()));
    }
    let posted = ana.act(|client, moment| client.post("tomatoes are red at last", moment));
    posted.expect("two are chosen")
}

/// Everything that one person sends, to everyone else.
pub fn deliver(from: &mut Someone, to: &mut [&mut Someone]) -> Vec<Envelope> {
    let sent = from.exchange(Vec::new());
    for other in to {
        other.exchange(sent.clone());
    }
    sent
}

pub fn shown(of: &Someone) -> Vec<Update> {
    of.client.updates(of.now)
}

/// The same update, with another time of writing.
pub fn written_at(envelope: &Envelope, at: u64) -> Envelope {
    let bytes = event_bytes(&envelope.sealed);
    let mut event = Event::decode(bytes).expect("nothing is encrypted here");
    event.at = at;
    let event = event.encode().expect("small enough");
    // The message key at the end stays.
    let key = &envelope.sealed[33 + bytes.len()..];
    Envelope {
        sealed: [&envelope.sealed[..33], event.as_slice(), key].concat(),
        ..envelope.clone()
    }
}

#[test]
fn nobody_gets_an_update_before_someone_is_chosen() {
    let [mut ana, ..] = four();
    assert_eq!(ana.client.chosen(), []);
    let posted = ana.act(|client, moment| client.post("anyone?", moment));
    assert_eq!(posted, Err(CommandError::NobodyChosen));
    assert_eq!(ana.exchange(Vec::new()), []);
}

#[test]
fn an_update_reaches_the_chosen_and_nobody_else() {
    let [mut ana, mut ben, mut eve, mut dan] = four();
    posted(&mut ana);
    let sent = deliver(&mut ana, &mut [&mut ben, &mut eve, &mut dan]);
    assert_eq!(sent.len(), 2);
    for who in [&ben, &eve] {
        let shown = shown(who);
        assert_eq!(shown.len(), 1);
        assert_eq!(
            (shown[0].text.as_str(), shown[0].from),
            ("tomatoes are red at last", Some(ANA))
        );
        assert!(
            who.client.contacts()[&ANA]
                .visible(who.now)
                .next()
                .is_none(),
            "not in the chat"
        );
    }
    assert_eq!(shown(&dan), []);
    assert_eq!(dan.client.contacts()[&ANA].messages, []);
}

/// Each copy is only the update: no identity, name, mailbox, count or ID of another recipient.
#[test]
fn no_copy_says_who_else_got_it() {
    let [mut ana, mut ben, mut eve, mut dan] = four();
    posted(&mut ana);
    let sent = deliver(&mut ana, &mut [&mut ben, &mut eve, &mut dan]);
    let text = Body::Text("tomatoes are red at last".to_owned());
    let mut ids = Vec::new();
    for envelope in &sent {
        assert_eq!(body(envelope), Body::Update(Box::new(text.clone())));
        let event = event_bytes(&envelope.sealed);
        let others = sent.iter().filter(|other| other.to != envelope.to);
        for mailbox in others.map(|other| other.to.0) {
            assert!(!event.windows(mailbox.len()).any(|part| part == mailbox));
        }
        for identity in [BEN, EVE, DAN].map(|one| one.0) {
            assert!(!event.windows(identity.len()).any(|part| part == identity));
        }
        ids.push(Event::decode(event).expect("plain").id);
    }
    ids.dedup();
    assert_eq!(ids.len(), 2, "copies cannot be matched by their IDs");
    let picture = ana.act(|client, moment| client.post_picture(&vec![9; 70_000], moment));
    picture.expect("two are chosen");
    let pieces: Vec<Body> = ana.exchange(Vec::new()).iter().map(body).collect();
    let of = |piece: &Body| match piece {
        Body::Update(inner) => match **inner {
            Body::Piece { of, .. } => of,
            _ => panic!("a piece"),
        },
        _ => panic!("an update"),
    };
    let mut pictures: Vec<EventId> = pieces.iter().map(of).collect();
    pictures.sort();
    pictures.dedup();
    assert_eq!(
        (pieces.len(), pictures.len()),
        (4, 2),
        "each copy has its own picture ID"
    );
}

/// A test with a fixed random source: every copy has its own wait between one and five minutes.
#[test]
fn copies_leave_at_their_own_random_times() {
    let [mut ana, ..] = four();
    let written = ana.now;
    posted(&mut ana);
    let mut left = Vec::new();
    for _ in 0..1_300 {
        ana.now += 250;
        for _ in ana.exchange_at_once(Vec::new()) {
            left.push(ana.now - written);
        }
    }
    assert_eq!(left.len(), 2);
    assert!(
        left.iter().all(|wait| (60_000..=310_000).contains(wait)),
        "{left:?}"
    );
    assert_ne!(left[0], left[1], "{left:?}");
}

#[test]
fn the_author_sees_how_many_got_it_and_never_who_looked() {
    let [mut ana, mut ben, mut eve, mut dan] = four();
    assert_eq!(ana.client.choose(DAN, true), Ok(()));
    posted(&mut ana);
    let sent = ana.exchange(Vec::new());
    let mut receipts = Vec::new();
    for who in [&mut ben, &mut eve] {
        let mut back = who.exchange(sent.clone());
        let _ = shown(who);
        back.extend(who.exchange(Vec::new()));
        assert!(
            back.iter()
                .all(|one| matches!(body(one), Body::Delivered(_))),
            "nothing says it was seen"
        );
        assert_eq!(back.len(), 1);
        receipts.extend(back);
    }
    dan.exchange(Vec::new());
    ana.exchange(receipts);
    let ours = shown(&ana);
    assert_eq!(ours.len(), 1);
    assert_eq!(
        (ours[0].from, ours[0].delivered, ours[0].sent_to),
        (None, 2, 3)
    );
}

#[test]
fn taking_an_update_back_erases_it_everywhere() {
    let [mut ana, mut ben, mut eve, mut dan] = four();
    let update = posted(&mut ana);
    deliver(&mut ana, &mut [&mut ben, &mut eve, &mut dan]);
    ana.act(|client, moment| client.take_back_update(update, moment))
        .unwrap();
    assert_eq!(shown(&ana), []);
    deliver(&mut ana, &mut [&mut ben, &mut eve, &mut dan]);
    assert_eq!((shown(&ben), shown(&eve)), (vec![], vec![]));
    let again = ana.act(|client, moment| client.take_back_update(update, moment));
    assert_eq!(again, Err(CommandError::NotPossible));
}
