// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The recovery phrase of our own account: made at the start, checked with three words, then deleted; old
//! accounts move to one in a new term (T40, T44, T46).

use crate::people::*;
use alkanet_crypto_core::{IdentitySigner, Moment, Random, Secret, Signer};
use alkanet_identity_core::{ASKED, Account, NotWritten, Own, Phrase, SavedAccount};
use test_support::random::Random as Seeded;

struct Source(Seeded);

impl Random for Source {
    fn fill(&mut self, bytes: &mut [u8]) {
        self.0.fill(bytes);
    }
}

fn source(seed: u64) -> Source {
    Source(Seeded::new(seed))
}

fn create(seed: u64) -> Own<Key> {
    let random = &mut source(seed);
    let phrase = Phrase::create(random, &Checker);
    Own::create(phrase, &PHONE, Moment { now: NOW, random })
}

fn words(own: &Own<Key>) -> Vec<String> {
    let phrase = own.pending().expect("the phrase is not written down yet");
    phrase.words().split(' ').map(String::from).collect()
}

fn right(own: &Own<Key>, asked: [usize; ASKED]) -> [String; ASKED] {
    let words = words(own);
    asked.map(|position| words[position - 1].clone())
}

fn answer(own: &mut Own<Key>, typed: &[String; ASKED]) -> Result<(), NotWritten> {
    let typed = [&*typed[0], &*typed[1], &*typed[2]];
    own.answer(typed, &mut source(99))
}

fn restore(saved: &SavedAccount<Secret, Vec<u8>>) -> Own<Key> {
    let saved = SavedAccount {
        recovery: saved.recovery.expose(),
        phrase: saved.phrase.expose(),
        main: saved.main.expose(),
        proof: &saved.proof[..],
    };
    Own::restore(&saved, PHONE.identity(), &Checker).expect("it was saved")
}

#[test]
fn a_new_account_is_the_key_of_its_phrase() {
    let random = &mut source(1);
    let phrase = Phrase::create(random, &Checker);
    let expected = phrase.key::<Key>().public();
    let own = Own::<Key>::create(phrase, &PHONE, Moment { now: NOW, random });
    assert_eq!(own.id(), &expected);
    assert!(own.is_main() && own.pending().is_some());
}

#[test]
fn right_words_delete_the_phrase_and_the_recovery_key() {
    let mut own = create(2);
    let asked = own.ask(&mut source(3)).unwrap();
    let mut typed = right(&own, asked);
    typed[0] = format!("  {} ", typed[0].to_uppercase());
    answer(&mut own, &typed).unwrap();
    assert!(own.pending().is_none() && own.is_main());
    assert!(own.ask(&mut source(4)).is_none());
    let saved = own.save();
    assert!(saved.recovery.expose().is_empty() && saved.phrase.expose().is_empty());
    assert_ne!(saved.main.expose().len(), 0, "the main key stays");
    let restored = restore(&saved);
    assert!(restored.is_main() && restored.pending().is_none());
    assert_eq!(restored.proof(), own.proof());
}

#[test]
fn one_wrong_word_changes_nothing_and_asks_other_positions() {
    let mut own = create(5);
    let asked = own.ask(&mut source(6)).unwrap();
    let mut typed = right(&own, asked);
    typed[2] = String::from("wrong");
    let Err(NotWritten::Wrong(next)) = answer(&mut own, &typed) else {
        panic!("a wrong word is refused");
    };
    assert_eq!(own.ask(&mut source(7)), Some(next));
    assert!(own.pending().is_some() && !own.save().phrase.expose().is_empty());
    // The old positions are no longer asked, unless they were chosen again.
    let old = right(&own, asked);
    assert!(next == asked || answer(&mut own, &old).is_err());
    let now = own.ask(&mut source(8)).unwrap();
    let typed = right(&own, now);
    answer(&mut own, &typed).unwrap();
    assert!(own.pending().is_none());
}

#[test]
fn the_same_word_at_two_positions_is_accepted_at_both() {
    let (mut own, twice) = (0..)
        .find_map(|seed| {
            let own = create(seed);
            let words = words(&own);
            let first = (0..12).find(|at| words[at + 1..].contains(&words[*at]))?;
            let second = (first + 1..12).find(|at| words[*at] == words[first])?;
            Some((own, [first + 1, second + 1]))
        })
        .unwrap();
    let (mut asked, random) = (own.ask(&mut source(1)).unwrap(), &mut source(2));
    while !twice.iter().all(|position| asked.contains(position)) {
        let Err(NotWritten::Wrong(next)) = own.answer(["", "", ""], random) else {
            panic!("empty words are wrong");
        };
        asked = next;
    }
    let typed = right(&own, asked);
    answer(&mut own, &typed).unwrap();
}

#[test]
fn the_positions_are_different_and_random() {
    let mut seen = [0_u32; 13];
    for seed in 0..600 {
        let mut own = create(seed);
        let asked = own.ask(&mut source(seed + 1_000)).unwrap();
        assert!(asked.iter().all(|position| (1..=12).contains(position)));
        assert!(asked[0] != asked[1] && asked[1] != asked[2] && asked[0] != asked[2]);
        for position in asked {
            seen[position] += 1;
        }
    }
    // Each position is expected 150 times.
    assert!(
        seen[1..].iter().all(|count| (90..210).contains(count)),
        "{seen:?}"
    );
}

#[test]
fn a_restart_before_the_check_shows_the_same_words() {
    let own = create(9);
    let saved = own.save();
    assert!(saved.recovery.expose().is_empty() && saved.phrase.expose().len() == 16);
    let restored = restore(&saved);
    assert_eq!(words(&restored), words(&own));
    assert_eq!(restored.id(), own.id());
}

/// An account from before phrases: a random recovery key on the main device.
fn old_account() -> Own<Key> {
    let own = create(10);
    let mut saved = own.save();
    saved.recovery = Secret::copy_from(&own.id().0[..1]);
    saved.phrase = Secret::new(Vec::new());
    let old = restore(&saved);
    assert!(old.pending().is_none());
    old
}

#[test]
fn an_old_account_moves_to_a_phrase_in_a_new_term() {
    let mut own = old_account();
    let before = own.proof().clone();
    let mut ben = Account::meet(own.id().clone(), before.clone(), NOW, &Checker).unwrap();
    let phrase = Phrase::create(&mut source(11), &Checker);
    let key = phrase.key::<Key>().public();
    assert!(own.migrate(
        phrase,
        Moment {
            now: NOW + 1,
            random: &mut source(12)
        }
    ));
    assert_eq!(own.id(), &before.terms[0].recovery);
    assert_eq!(own.proof().terms.len(), 2);
    assert_eq!(own.proof().terms[1].recovery, key);
    assert_eq!(own.proof().terms[1].main, before.terms[0].main);
    assert_eq!(own.proof().list.issue.term, 2);
    let news = ben.learn(own.proof().clone(), NOW + 1, &Checker).unwrap();
    assert!(news.phrase_replaced && !news.main_replaced);
    assert!(news.added.is_empty() && news.removed.is_empty());
}

#[test]
fn a_moved_account_saves_only_its_phrase_and_moves_once() {
    let mut own = old_account();
    let phrase = Phrase::create(&mut source(11), &Checker);
    let moment = Moment {
        now: NOW + 1,
        random: &mut source(12),
    };
    assert!(own.migrate(phrase, moment));
    let saved = own.save();
    assert!(saved.recovery.expose().is_empty() && saved.phrase.expose().len() == 16);
    assert_eq!(restore(&saved).proof(), own.proof());
    let again = Phrase::create(&mut source(13), &Checker);
    assert!(!own.migrate(
        again,
        Moment {
            now: NOW,
            random: &mut source(14)
        }
    ));
}

#[test]
fn accounts_with_a_phrase_or_without_a_key_never_move() {
    let mut own = create(15);
    let phrase = || Phrase::create(&mut source(16), &Checker);
    assert!(!own.migrate(
        phrase(),
        Moment {
            now: NOW,
            random: &mut source(17)
        }
    ));
    let asked = own.ask(&mut source(18)).unwrap();
    let typed = right(&own, asked);
    answer(&mut own, &typed).unwrap();
    assert!(!own.migrate(
        phrase(),
        Moment {
            now: NOW,
            random: &mut source(19)
        }
    ));
    let mut member = old_account_with_laptop();
    assert!(!member.migrate(
        phrase(),
        Moment {
            now: NOW,
            random: &mut source(20)
        }
    ));
    assert!(member.pending().is_none() && member.ask(&mut source(21)).is_none());
    assert!(!member.is_main() && member.save().phrase.expose().is_empty());
}

/// Another own device of an old account: it holds no key, so it never makes a phrase.
fn old_account_with_laptop() -> Own<Key> {
    let mut own = old_account();
    let joined = join(own.id(), &LAPTOP);
    own.add(
        joined,
        Moment {
            now: NOW,
            random: &mut source(22),
        },
        &Checker,
    )
    .expect("the laptop joined");
    Own::member(own.proof().clone(), LAPTOP.identity()).expect("the laptop is listed")
}
