// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Accounts that changed often are too large for one event, and arrive in parts. A contact or a stranger cannot
//! use the parts to fill memory or to mix accounts. See the threats "a contact fills memory or mixes accounts with
//! parts of a proof" and "a relay hides a newer list".

use crate::people::*;
use crate::plain::{Key, Plain, real_sizes};
use alkanet_crypto_core::{AccountKey, Identity, Signer};
use alkanet_envelope_core::{AccountPart, Body, Envelope, EventId, Known, Reader, Writer};
use alkanet_identity_core::{
    Device, DeviceList, Introduction, Issue, Named, Proof, RENEW_AFTER, Term,
};
use alkanet_messaging_core::{Client, CommandError, Place, Standing};

const HOUR: u64 = 3_600_000;

fn place(key: u8) -> Place {
    Place {
        chat: None,
        key: vec![key],
    }
}

/// The account gets this many terms, each with a new phrase, and this many devices, as after many changes.
pub fn grow(someone: &mut Someone, terms: u64, devices: u8) {
    let saved = someone.client.everything().expect("it can be saved");
    let mut account = Reader::new(&saved[&place(8)][1..]);
    let main = Key::restore(account.sized().expect("a key")).expect("a key");
    let proof = Proof::decode(account.sized().expect("a proof")).expect("a proof");
    let mut recovery = Reader::new(&saved[&place(9)][1..]);
    let mut recovery = Key::restore(recovery.sized().expect("a key")).expect("a key");
    let id = proof.account().expect("an account").clone();
    let random = &mut someone.random;
    let mut all = proof.terms.clone();
    for number in 2..=terms {
        let next = Key::create(random);
        let named = Named {
            recovery: next.public(),
            main: main.public(),
        };
        all.push(Term::sign(&id, number, named, &recovery, random));
        recovery = next;
    }
    let mut list = proof.list.devices.clone();
    for number in 1..devices {
        let device = Plain::new(Identity([100 + number; 33]));
        list.push(Device::join(&id, &device, &Key::create(random), random));
    }
    let issue = Issue {
        term: terms,
        number: 1,
        at: someone.now,
    };
    let list = DeviceList::sign(&id, issue, list, &main, random);
    let proof = Proof { terms: all, list };
    let account = Writer::new().byte(saved[&place(8)][0]);
    let account = account
        .sized(main.save().expose())
        .sized(&proof.encode())
        .finish();
    let recovery = Writer::new()
        .byte(1)
        .sized(recovery.save().expose())
        .finish();
    someone.restart(|records| {
        records.insert(place(8), account);
        records.insert(place(9), recovery);
    });
}

pub fn parts_in(sent: &[Envelope]) -> Vec<Envelope> {
    let is_part = |envelope: &&Envelope| matches!(body(envelope), Body::AccountPart(_));
    sent.iter().filter(is_part).cloned().collect()
}

fn known(someone: &Someone, of: Identity) -> Option<Known> {
    someone.client.contacts()[&of].known_list()
}

/// Ana's account changed 20 times, and she has 5 devices. Ben writes with the old list, and is shown the new one.
fn large_account_shown_to_ben(reversed: bool) -> (Someone, Someone) {
    let (mut ana, mut ben) = ana_and_ben();
    grow(&mut ana, 20, 5);
    ben.write(ANA, "hi").expect("Ana is known");
    let sent = ana.exchange(ben.exchange(Vec::new()));
    let mut parts = parts_in(&sent);
    assert_eq!(parts.len(), 3, "about 140 KB in parts of 64 KB");
    assert!(parts.iter().all(|part| part.sealed.len() > 65_536));
    if reversed {
        parts.reverse();
    }
    ben.exchange(parts);
    (ana, ben)
}

#[test]
fn an_account_that_fits_one_event_is_sent_as_before() {
    real_sizes();
    let (mut ana, mut ben) = ana_and_ben();
    ana.now += RENEW_AFTER + HOUR;
    ana.restart(|_| {});
    let sent = ana.exchange(Vec::new());
    assert_eq!(parts_in(&sent), []);
    let accounts = sent
        .iter()
        .filter(|one| matches!(body(one), Body::Account(_)));
    assert_eq!(accounts.count(), 1);
    ben.exchange(sent);
    assert_eq!(known(&ben, ANA), Some(Known { term: 1, number: 2 }));
}

#[test]
fn a_large_account_arrives_in_parts_and_is_learned() {
    real_sizes();
    for reversed in [false, true] {
        let (_, ben) = large_account_shown_to_ben(reversed);
        assert_eq!(
            known(&ben, ANA),
            Some(Known {
                term: 20,
                number: 1
            })
        );
        assert_eq!(ben.standing(ANA), Some(Standing::Confirmed));
        assert_eq!(ben.client.joining(), 0, "nothing is left in memory");
    }
}

fn part(of: u8, number: u8, hash: u8) -> Body {
    Body::AccountPart(AccountPart {
        of: EventId([of; 16]),
        hash: [hash; 32],
        part: number,
        parts: 2,
        bytes: vec![5; 100],
    })
}

#[test]
fn a_contact_keeps_at_most_one_account_in_parts_in_memory() {
    real_sizes();
    let (mut ana, mut ben) = ana_and_ben();
    let parts = (0..100)
        .map(|of| from_ana(&mut ana, part(of, 0, 1)))
        .collect();
    ben.exchange(parts);
    assert_eq!(ben.client.joining(), 1);
}

#[test]
fn a_part_that_contradicts_an_earlier_one_drops_the_account() {
    real_sizes();
    let (mut ana, mut ben) = ana_and_ben();
    grow(&mut ana, 20, 5);
    ben.write(ANA, "hi").unwrap();
    let mut parts = parts_in(&ana.exchange(ben.exchange(Vec::new())));
    let Body::AccountPart(real) = body(&parts[1]) else {
        panic!("a part");
    };
    let other = Body::AccountPart(AccountPart {
        bytes: vec![1; 10],
        ..real
    });
    let hostile = forge(&parts[1], ANA, &parts[1], other);
    parts.insert(1, hostile);
    ben.exchange(parts);
    assert_eq!(known(&ben, ANA), Some(Known { term: 1, number: 1 }));
    assert!(ben.texts(ANA).is_empty(), "nothing is shown");
}

#[test]
fn parts_wait_at_most_a_day() {
    real_sizes();
    let (mut ana, mut ben) = ana_and_ben();
    grow(&mut ana, 20, 5);
    ben.write(ANA, "hi").unwrap();
    let mut parts = parts_in(&ana.exchange(ben.exchange(Vec::new())));
    let last = parts.split_off(1);
    ben.exchange(parts);
    assert_eq!(ben.client.joining(), 1);
    ben.now += 25 * HOUR;
    ben.exchange(last);
    assert_eq!(known(&ben, ANA), Some(Known { term: 1, number: 1 }));
}

#[test]
fn strangers_keep_at_most_4_accounts_in_parts_in_memory() {
    real_sizes();
    let mut ben = Someone::new(BEN);
    let forged: Vec<Envelope> = (0..10)
        .map(|number| {
            let mut stranger = Someone::new(Identity([50 + number; 33]));
            let invite = ben.invite();
            stranger.accept(&invite).unwrap();
            let hello = stranger.exchange(Vec::new()).remove(0);
            forge(&hello, stranger.client.me(), &hello, part(number, 0, 1))
        })
        .collect();
    ben.exchange(forged);
    assert_eq!(ben.client.joining(), 4);
    assert!(ben.client.contacts().is_empty());
}

#[test]
fn a_stranger_introduces_a_large_account_in_parts_in_any_order() {
    real_sizes();
    let (mut ana, mut ben) = (Someone::new(ANA), Someone::new(BEN));
    grow(&mut ana, 20, 5);
    let invite = ben.invite();
    ana.accept(&invite).unwrap();
    let mut parts = parts_in(&ana.exchange(Vec::new()));
    assert_eq!(parts.len(), 3);
    parts.reverse();
    ben.exchange(parts);
    assert!(
        ben.client.contacts().contains_key(&ANA),
        "Ana asks to be a contact"
    );
    assert_eq!(ben.client.joining(), 0);
}

#[test]
fn a_card_too_large_for_a_relay_is_not_put_up() {
    real_sizes();
    let mut fits = Someone::new(ANA);
    assert!(fits.act(Client::open_address).is_ok());
    let mut large = Someone::new(BEN);
    grow(&mut large, 20, 5);
    let opened = large.act(Client::open_address);
    assert_eq!(opened, Err(CommandError::TooManyChanges));
    assert_eq!(large.client.public_address(), None);
}

/// The numbers of the terms in the account events that were sent.
fn shown_terms(sent: &[Envelope]) -> Vec<Vec<u64>> {
    let shown = sent.iter().filter_map(|one| match body(one) {
        Body::Account(bytes) => Some(Introduction::decode(&bytes).expect("an introduction")),
        _ => None,
    });
    let numbers = |shown: Introduction| shown.proof.terms.iter().map(|term| term.number).collect();
    shown.map(numbers).collect()
}

// ADR-0075: a contact is shown only the terms it does not know.
#[test]
fn a_contact_is_shown_only_the_terms_it_misses_in_one_event() {
    real_sizes();
    let (mut ana, mut ben) = ana_and_ben();
    grow(&mut ana, 2, 5);
    ben.write(ANA, "hi").expect("Ana is known");
    let sent = ana.exchange(ben.exchange(Vec::new()));
    assert_eq!(parts_in(&sent), [], "one term and 5 devices fit one event");
    assert_eq!(shown_terms(&sent), [vec![2]]);
    ben.exchange(sent);
    assert_eq!(known(&ben, ANA), Some(Known { term: 2, number: 1 }));
    assert_eq!(ben.standing(ANA), Some(Standing::Confirmed));
}

// ADR-0075: an older version refuses a partial proof, and a lost one is not resent as such.
#[test]
fn a_contact_still_behind_a_day_later_gets_the_whole_chain() {
    real_sizes();
    let (mut ana, mut ben) = ana_and_ben();
    grow(&mut ana, 3, 2);
    ben.write(ANA, "hi").expect("Ana is known");
    let lost = ana.exchange(ben.exchange(Vec::new()));
    assert_eq!(shown_terms(&lost), [vec![2, 3]]);
    ana.now += 25 * HOUR;
    ben.write(ANA, "still there?").expect("Ana is known");
    let sent = ana.exchange(ben.exchange(Vec::new()));
    assert_eq!(shown_terms(&sent), [vec![1, 2, 3]]);
    ben.exchange(sent);
    assert_eq!(known(&ben, ANA), Some(Known { term: 3, number: 1 }));
}
