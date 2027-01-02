// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Attacks by someone between a person and a relay, such as the network or a Tor program. See ADR-0027.

use alkanet_crypto_core::{AnswerKey, CryptoError, RelayKey, RequestSealer};
use alkanet_crypto_signal::{RelayIdentity, Requests, SystemRandom};

const REQUEST: &[u8] = b"open mailbox 7 with secret 9";

fn relay() -> RelayIdentity {
    RelayIdentity::create(&mut SystemRandom)
}

fn ask(relay: &RelayIdentity) -> (Vec<u8>, AnswerKey) {
    let sealed = Requests.seal_request(relay.public(), REQUEST, &mut SystemRandom);
    sealed.expect("the relay has a good key")
}

fn never(_: &[u8]) -> Vec<u8> {
    unreachable!("it was changed, or is for another relay")
}

#[test]
fn a_relay_reads_a_request_and_we_read_its_answer() {
    let relay = relay();
    let (sealed, key) = ask(&relay);
    // The relay was restarted with its saved key.
    let relay = RelayIdentity::restore(&relay.save()).unwrap();
    for text in [b"done".as_slice(), b""] {
        let answer = relay.answer(&sealed, &mut SystemRandom, |request| {
            assert_eq!(request, REQUEST);
            text.to_vec()
        });
        let opened = Requests.open_answer(&key, &answer.unwrap());
        assert_eq!(opened.unwrap(), text);
    }
}

#[test]
fn nobody_on_the_way_can_read_or_change_a_request() {
    let relay = relay();
    let (sealed, key) = ask(&relay);
    for secret in [REQUEST, key.expose()] {
        let shown = |part: &[u8]| secret.windows(8).any(|secret| secret == part);
        assert!(!sealed.windows(8).any(shown));
    }
    for position in 0..sealed.len() {
        let mut changed = sealed.clone();
        changed[position] ^= 1;
        let answer = relay.answer(&changed, &mut SystemRandom, never);
        assert_eq!(answer, Err(CryptoError::Invalid), "byte {position}");
        let cut = relay.answer(&sealed[..position], &mut SystemRandom, never);
        assert_eq!(cut, Err(CryptoError::Invalid), "{position} bytes");
    }
    let other = self::relay().answer(&sealed, &mut SystemRandom, never);
    assert_eq!(other, Err(CryptoError::Invalid));
}

/// Otherwise someone could say that a message was taken, and throw it away.
#[test]
fn an_answer_cannot_be_forged_or_used_for_another_request() {
    let relay = relay();
    let ((first, first_key), (_, second_key)) = (ask(&relay), ask(&relay));
    let answer = relay.answer(&first, &mut SystemRandom, |_| b"done".to_vec());
    let answer = answer.unwrap();
    let open = |key, answer: &[u8]| Requests.open_answer(key, answer);
    assert_eq!(open(&first_key, &answer).unwrap(), b"done");
    assert_eq!(open(&second_key, &answer), Err(CryptoError::Invalid));
    for position in 0..answer.len() {
        let mut changed = answer.clone();
        changed[position] ^= 1;
        assert_eq!(open(&first_key, &changed), Err(CryptoError::Invalid));
        assert_eq!(
            open(&first_key, &answer[..position]),
            Err(CryptoError::Invalid)
        );
    }
}

/// AES-GCM fails completely if one key seals two answers with the same number.
#[test]
fn a_repeated_request_is_never_answered_with_the_same_number() {
    let relay = relay();
    let (sealed, _) = ask(&relay);
    let number = || {
        let answer = relay.answer(&sealed, &mut SystemRandom, |_| b"done".to_vec());
        answer.unwrap()[1..13].to_vec()
    };
    assert_ne!(number(), number());
}

/// With such a key, everyone could compute what a request is encrypted with.
#[test]
fn weak_relay_keys_are_refused() {
    let mut one = [0; 32];
    one[0] = 1;
    for weak in [[0; 32], one] {
        let sealed = Requests.seal_request(RelayKey(weak), REQUEST, &mut SystemRandom);
        assert_eq!(sealed.err(), Some(CryptoError::Invalid));
    }
}
