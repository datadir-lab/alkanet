// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What sessions promise, checked with the real library.

use alkanet_crypto_core::{
    AccountKey, CryptoError, Identity, IdentitySigner, Moment, PublicKey, Sessions, Signer,
};
use alkanet_crypto_signal::{SignalSessions, SigningKey};

const NOW: u64 = 1_766_700_000_000;

struct Seeded(test_support::random::Random);

impl alkanet_crypto_core::Random for Seeded {
    fn fill(&mut self, bytes: &mut [u8]) {
        self.0.fill(bytes);
    }
}

struct Person {
    sessions: SignalSessions,
    random: Seeded,
}

impl Person {
    fn new(seed: u64) -> Self {
        let mut random = Seeded(test_support::random::Random::new(seed));
        let sessions = SignalSessions::new(&mut random);
        Self { sessions, random }
    }

    fn me(&self) -> Identity {
        self.sessions.identity()
    }

    fn publish(&mut self) -> Vec<u8> {
        let moment = Moment {
            now: NOW,
            random: &mut self.random,
        };
        self.sessions
            .publish_keys(moment)
            .expect("keys can be made")
    }

    fn start(&mut self, keys: &[u8]) -> Result<Identity, CryptoError> {
        let moment = Moment {
            now: NOW,
            random: &mut self.random,
        };
        self.sessions.start(keys, moment)
    }

    fn seal(&mut self, to: Identity, text: &str) -> Vec<u8> {
        let moment = Moment {
            now: NOW,
            random: &mut self.random,
        };
        self.sessions
            .seal(to, text.as_bytes(), moment)
            .expect("there is a session")
    }

    fn open(&mut self, from: Option<Identity>, sealed: &[u8]) -> Result<String, CryptoError> {
        let moment = Moment {
            now: NOW,
            random: &mut self.random,
        };
        let (sender, event) = self.sessions.open(from, sealed, moment)?;
        assert!(from.is_none_or(|from| from == sender));
        Ok(String::from_utf8(event).expect("tests write text"))
    }
}

/// Ana and Ben after Ben used Ana's keys and wrote "hello", which Ana has read.
fn ana_and_ben() -> (Person, Person) {
    let (mut ana, mut ben) = (Person::new(1), Person::new(2));
    assert_eq!(ben.start(&ana.publish()), Ok(ana.me()));
    let hello = ben.seal(ana.me(), "hello");
    assert_eq!(ana.open(None, &hello).as_deref(), Ok("hello"));
    (ana, ben)
}

fn contains(bytes: &[u8], part: &[u8]) -> bool {
    bytes.windows(part.len()).any(|window| window == part)
}

#[test]
fn two_people_can_talk() {
    let (mut ana, mut ben) = ana_and_ben();
    for text in ["one", "two", "three"] {
        let sealed = ana.seal(ben.me(), text);
        assert_eq!(ben.open(Some(ana.me()), &sealed).as_deref(), Ok(text));
        let sealed = ben.seal(ana.me(), text);
        assert_eq!(ana.open(Some(ben.me()), &sealed).as_deref(), Ok(text));
    }
}

#[test]
fn messages_can_arrive_late_and_in_any_order() {
    let (mut ana, mut ben) = ana_and_ben();
    let sealed = ["one", "two", "three"].map(|text| (text, ben.seal(ana.me(), text)));
    for (text, sealed) in sealed.iter().rev() {
        assert_eq!(ana.open(Some(ben.me()), sealed).as_deref(), Ok(*text));
    }
}

#[test]
fn a_message_opens_once() {
    let (mut ana, mut ben) = ana_and_ben();
    let sealed = ben.seal(ana.me(), "once");
    assert!(ana.open(Some(ben.me()), &sealed).is_ok());
    assert_eq!(
        ana.open(Some(ben.me()), &sealed),
        Err(CryptoError::Repeated)
    );
}

#[test]
fn damage_is_noticed_and_does_no_harm() {
    let (mut ana, mut ben) = ana_and_ben();
    let sealed = ben.seal(ana.me(), "intact");
    for position in 0..sealed.len() {
        let mut damaged = sealed.clone();
        damaged[position] ^= 1;
        assert_eq!(
            ana.open(Some(ben.me()), &damaged),
            Err(CryptoError::Invalid),
            "{position}"
        );
    }
    assert_eq!(
        ana.open(Some(ben.me()), &sealed[..20]),
        Err(CryptoError::Invalid)
    );
    assert_eq!(ana.open(Some(ben.me()), &sealed).as_deref(), Ok("intact"));
}

#[test]
fn nobody_else_can_read_or_pretend() {
    let (mut ana, mut ben) = ana_and_ben();
    let mut eve = Person::new(3);
    let sealed = ben.seal(ana.me(), "for Ana");
    assert_eq!(eve.open(Some(ben.me()), &sealed), Err(CryptoError::Invalid));

    eve.start(&ana.publish()).unwrap();
    let pretending = eve.seal(ana.me(), "I am Ben");
    assert_eq!(
        ana.open(Some(ben.me()), &pretending),
        Err(CryptoError::Invalid)
    );
}

#[test]
fn sealed_messages_do_not_show_who_wrote_them() {
    let (mut ana, mut ben) = (Person::new(1), Person::new(2));
    let keys = ana.publish();
    ben.start(&keys).unwrap();
    let first = ben.seal(ana.me(), "hello");
    assert!(contains(&keys, &ana.me().0[1..]), "the search works");
    for person in [&ana, &ben] {
        assert!(!contains(&first, &person.me().0[1..]));
    }
}

#[test]
fn published_keys_work_for_one_person_and_are_deleted() {
    let (mut ana, mut ben, mut eve) = (Person::new(1), Person::new(2), Person::new(3));
    let keys = ana.publish();
    assert_eq!(ana.sessions.unused_keys(), 1);
    ben.start(&keys).unwrap();
    eve.start(&keys).unwrap();
    let (first, second) = (ben.seal(ana.me(), "first"), ben.seal(ana.me(), "second"));
    let late = eve.seal(ana.me(), "late");
    assert!(ana.open(None, &first).is_ok());
    assert_eq!(ana.sessions.unused_keys(), 0);
    assert_eq!(
        ana.open(None, &second).as_deref(),
        Ok("second"),
        "same session"
    );
    assert_eq!(ana.open(None, &late), Err(CryptoError::Invalid));
}

#[test]
fn damaged_keys_do_not_start_a_session() {
    let (mut ana, mut ben) = (Person::new(1), Person::new(2));
    let keys = ana.publish();
    // Every part except the number and the one-time key is signed or is the signer.
    for position in (0..keys.len()).filter(|position| !(1..9).contains(position)) {
        let one_time = 50..83;
        if one_time.contains(&position) || position % 7 != 0 && position > 200 {
            continue;
        }
        let mut damaged = keys.clone();
        damaged[position] ^= 1;
        assert_eq!(ben.start(&damaged), Err(CryptoError::Invalid), "{position}");
    }
    assert!(ben.start(&keys[..keys.len() - 1]).is_err());
    assert_eq!(ben.start(&keys), Ok(ana.me()));
}

#[test]
fn writing_needs_a_session() {
    let (mut ana, ben) = (Person::new(1), Person::new(2));
    let moment = Moment {
        now: NOW,
        random: &mut ana.random,
    };
    let sealed = ana.sessions.seal(ben.me(), b"hi", moment);
    assert_eq!(sealed, Err(CryptoError::NoSession));
}

/// Eve has Ana's identity key and unused keys from Ben, and can write to the mailbox that is for Ana.
#[test]
fn an_existing_chat_accepts_no_second_session() {
    let (mut ana, mut ben) = ana_and_ben();
    let saved = ana.sessions.save().unwrap();
    let mut eve = Person::new(9);
    eve.sessions = SignalSessions::restore(saved.expose()).unwrap();
    assert_eq!(eve.start(&ben.publish()), Ok(ben.me()));
    let forged = eve.seal(ben.me(), "I am Ana");
    assert_eq!(ben.sessions.sender(&forged), Some(ana.me()));
    let opened = ben.open(Some(ana.me()), &forged);
    assert_eq!(opened, Err(CryptoError::Invalid));
    let sealed = ben.seal(ana.me(), "for Ana");
    assert_eq!(ana.open(Some(ben.me()), &sealed).as_deref(), Ok("for Ana"));
    assert!(eve.open(Some(ben.me()), &sealed).is_err());
}

#[test]
fn public_keys_do_not_tell_how_many_were_made() {
    let mut ana = Person::new(1);
    // The number follows the version.
    let numbers: Vec<_> = (0..20).map(|_| ana.publish()[1..9].to_vec()).collect();
    let small = numbers.iter().filter(|number| number[..6] == [0; 6]);
    assert_eq!(small.count(), 0, "{numbers:?}");
    let rising = numbers.windows(2).filter(|pair| pair[0] < pair[1]).count();
    assert!((3..17).contains(&rising), "{numbers:?}");
}

#[test]
fn withdrawn_keys_start_no_session() {
    let (mut ana, mut ben) = (Person::new(1), Person::new(2));
    let (keys, others) = (ana.publish(), ana.publish());
    ben.start(&keys).unwrap();
    let hello = ben.seal(ana.me(), "hello");
    ana.sessions.withdraw_keys(&keys);
    assert_eq!(ana.sessions.unused_keys(), 1);
    assert!(ana.open(None, &hello).is_err());
    let mut eve = Person::new(3);
    eve.start(&others).unwrap();
    let hello = eve.seal(ana.me(), "hello");
    assert_eq!(ana.open(None, &hello).as_deref(), Ok("hello"));
}

/// The parts of a first message that is too large for one event may arrive in any order. Whichever arrives first
/// starts the session, and the others are opened with it.
#[test]
fn first_messages_open_in_any_order_while_the_session_is_kept() {
    let (mut ana, mut ben) = (Person::new(1), Person::new(2));
    let keys = ana.publish();
    ben.start(&keys).unwrap();
    let parts = ["one", "two", "three"].map(|part| ben.seal(ana.me(), part));
    for (sealed, part) in parts.iter().rev().zip(["three", "two", "one"]) {
        assert_eq!(ana.sessions.sender(sealed), Some(ben.me()));
        assert_eq!(ana.open(None, sealed).as_deref(), Ok(part));
    }
}

/// Until the other side answers, every message starts the session again.
#[test]
fn repeated_first_messages_belong_to_the_same_session() {
    let (mut ana, mut ben) = ana_and_ben();
    for text in ["still", "no", "answer"] {
        let sealed = ben.seal(ana.me(), text);
        assert_eq!(ana.sessions.sender(&sealed), Some(ben.me()));
        assert_eq!(ana.open(Some(ben.me()), &sealed).as_deref(), Ok(text));
    }
    let answer = ana.seal(ben.me(), "here");
    assert_eq!(ana.sessions.sender(&answer), None);
    ben.open(Some(ana.me()), &answer).unwrap();
}

#[test]
fn every_account_has_its_own_code() {
    let mut random = Seeded(test_support::random::Random::new(5));
    let mut account = || SigningKey::create(&mut random).public();
    let (ana, ben) = (account(), account());
    let (one, two) = (Person::new(1).sessions, Person::new(2).sessions);
    let code = one.safety_code(&ana).unwrap();
    assert_eq!(code.len(), 30);
    assert!(code.bytes().all(|digit| digit.is_ascii_digit()));
    assert_eq!(two.safety_code(&ana), Ok(code.clone()));
    assert_ne!(one.safety_code(&ben), Ok(code));
    assert!(one.safety_code(&PublicKey(Vec::new())).is_err());
}
