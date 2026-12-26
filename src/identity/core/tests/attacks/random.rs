// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! An attacker who tries everything that stolen keys allow, in random order.

use crate::people::{Checker, EVIL, Hand, Key, NOW, STORIES, TRIES, contact, identities};
use alkanet_identity_core::{Account, Proof, Refused};
use test_support::random::Random;
use test_support::seeds::for_each_seed;

fn pick<T: Copy>(random: &mut Random, from: &[T]) -> T {
    let index = random.below(from.len() as u64);
    from[usize::try_from(index).expect("lists are short")]
}

/// The true history of an account, and the keys that were stolen before they were replaced.
struct Story {
    owner: Hand,
    proofs: Vec<Proof>,
    stolen: Vec<Key>,
    main: Key,
    devices: Vec<Key>,
}

/// The owner adds, removes and replaces things. At the end, no key in use is stolen.
fn story(random: &mut Random) -> Story {
    let (mut phrase, mut main) = (Key(1), Key(2));
    let mut unused = (3..200).map(Key);
    let mut owner = Hand::create(phrase, main);
    let (mut devices, mut stolen, mut number) = (vec![main], vec![EVIL], 1);
    let mut proofs = vec![owner.list(main, number, NOW, &devices)];
    for step in 0..12 {
        let new = unused.next().expect("there are enough keys");
        // The last step is always a recovery, because the thief may have the main device.
        match if step == 11 { 3 } else { random.below(4) } {
            0 if devices.len() < 5 => devices.push(new),
            1 if devices.len() > 1 => stolen.push(devices.remove(1)),
            2 => {
                owner.recover(phrase, new, main);
                stolen.push(phrase);
                (phrase, number) = (new, 0);
            }
            _ => {
                stolen.push(main);
                devices[0] = new;
                owner.recover(phrase, phrase, new);
                (main, number) = (new, 0);
            }
        }
        number += 1;
        proofs.push(owner.list(main, number, NOW, &devices));
    }
    Story {
        owner,
        proofs,
        stolen,
        main,
        devices,
    }
}

/// Anything that the attacker can make from what was public and the stolen keys.
fn forge(random: &mut Random, story: &Story) -> Proof {
    let mut hand = story.owner.clone();
    let known = random.below(hand.terms.len() as u64) + 1;
    hand.terms.truncate(usize::try_from(known).expect("small"));
    let keys = &story.stolen;
    for _ in 0..random.below(3) {
        let (signer, phrase, main) = (pick(random, keys), pick(random, keys), pick(random, keys));
        hand.recover(signer, phrase, main);
    }
    let main = pick(random, keys);
    let others = (0..random.below(3)).map(|_| pick(random, keys));
    let mut devices = vec![main];
    devices.extend(others.collect::<Vec<_>>());
    let number = pick(random, &[1, 2, 5, u64::MAX]);
    hand.list(main, number, NOW, &devices)
}

#[test]
fn keys_that_were_replaced_never_get_in_again() {
    for_each_seed(STORIES, |seed| {
        let mut random = Random::new(seed);
        let story = story(&mut random);
        let last = story.proofs.last().expect("there is one").clone();
        let mut ben = contact(&story.owner, last.clone());
        assert_eq!(story.devices[0], story.main);
        for _ in 0..TRIES {
            let forged = forge(&mut random, &story);
            assert!(ben.learn(forged, NOW, &Checker).is_err());
            assert_eq!(ben.proof(), &last);
            // Blocking is allowed: the attacker shows that a phrase was in two hands.
            ben.unblock();
            assert_eq!(ben.devices(NOW), identities(&story.devices));
        }
    });
}

#[test]
fn the_order_of_news_does_not_matter() {
    for_each_seed(STORIES, |seed| {
        let mut random = Random::new(seed);
        let story = story(&mut random);
        let mut ben = contact(&story.owner, story.proofs[0].clone());
        let mut waiting = story.proofs.clone();
        while !waiting.is_empty() {
            let index = usize::try_from(random.below(waiting.len() as u64)).expect("small");
            let result = ben.learn(waiting.swap_remove(index), NOW, &Checker);
            assert!(!matches!(result, Err(Refused::Invalid | Refused::Conflict)));
        }
        assert_eq!(Some(ben.proof()), story.proofs.last());
        assert!(!ben.is_blocked());
    });
}

#[test]
fn someone_new_accepts_only_the_true_account() {
    for_each_seed(STORIES, |seed| {
        let mut random = Random::new(seed);
        let story = story(&mut random);
        // The first phrase stands for the account. Here, it was never stolen.
        let mut without = Story {
            stolen: story
                .stolen
                .iter()
                .copied()
                .filter(|key| *key != Key(1))
                .collect(),
            ..story
        };
        without.owner.terms.truncate(1);
        without.stolen.retain(|key| *key != Key(2));
        for _ in 0..TRIES {
            let forged = forge(&mut random, &without);
            let met = Account::meet(without.owner.account.clone(), forged, NOW, &Checker);
            assert!(met.is_err());
        }
    });
}
