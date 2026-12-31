// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Devices that are saved, closed and opened again.

use alkanet_crypto_core::{CryptoError, Identity, IdentitySigner, Moment, Random, Sessions};
use alkanet_crypto_signal::SignalSessions;

struct Seeded(test_support::random::Random);

impl Random for Seeded {
    fn fill(&mut self, bytes: &mut [u8]) {
        self.0.fill(bytes);
    }
}

fn moment(random: &mut Seeded) -> Moment<'_> {
    Moment {
        now: 1_766_700_000_000,
        random,
    }
}

/// The same device after a restart, with the sessions with `known`.
fn restart(sessions: &SignalSessions, known: &[Identity]) -> SignalSessions {
    let saved = sessions.save().expect("keys can be saved");
    let mut again = SignalSessions::restore(saved.expose()).expect("we wrote it");
    for with in known {
        let session = sessions.save_session(*with).expect("there is a session");
        again
            .restore_session(*with, session.expose())
            .expect("we wrote it");
    }
    again
}

#[test]
fn a_conversation_continues_after_every_restart() {
    let mut random = Seeded(test_support::random::Random::new(1));
    let mut ana = SignalSessions::new(&mut random);
    let mut ben = SignalSessions::new(&mut random);
    let (ana_id, ben_id) = (ana.identity(), ben.identity());
    let keys = ana.publish_keys(moment(&mut random)).unwrap();
    ana = restart(&ana, &[]);
    assert_eq!(ana.identity(), ana_id);
    assert_eq!(ben.start(&keys, moment(&mut random)), Ok(ana_id));
    let hello = ben.seal(ana_id, b"hello", moment(&mut random)).unwrap();
    let opened = ana.open(None, &hello, moment(&mut random));
    assert_eq!(opened, Ok((ben_id, b"hello".to_vec())));
    assert_eq!(ana.unused_keys(), 0);
    for text in [b"one", b"two"] {
        (ana, ben) = (restart(&ana, &[ben_id]), restart(&ben, &[ana_id]));
        let sealed = ana.seal(ben_id, text, moment(&mut random)).unwrap();
        let opened = ben.open(Some(ana_id), &sealed, moment(&mut random));
        assert_eq!(opened, Ok((ana_id, text.to_vec())));
        let sealed = ben.seal(ana_id, text, moment(&mut random)).unwrap();
        let opened = ana.open(Some(ben_id), &sealed, moment(&mut random));
        assert_eq!(opened, Ok((ben_id, text.to_vec())));
        ana = restart(&ana, &[ben_id]);
        let repeated = ana.open(Some(ben_id), &sealed, moment(&mut random));
        assert_eq!(repeated, Err(CryptoError::Repeated));
    }
}

#[test]
fn a_forgotten_session_is_gone() {
    let mut random = Seeded(test_support::random::Random::new(2));
    let mut ana = SignalSessions::new(&mut random);
    let mut ben = SignalSessions::new(&mut random);
    let keys = ana.publish_keys(moment(&mut random)).unwrap();
    ben.start(&keys, moment(&mut random)).unwrap();
    ben.forget(ana.identity());
    assert_eq!(
        ben.save_session(ana.identity()).err(),
        Some(CryptoError::NoSession)
    );
    let sealed = ben.seal(ana.identity(), b"hello", moment(&mut random));
    assert_eq!(sealed, Err(CryptoError::NoSession));
}

#[test]
fn damaged_keys_are_refused() {
    let mut random = Seeded(test_support::random::Random::new(3));
    let mut ana = SignalSessions::new(&mut random);
    ana.publish_keys(moment(&mut random)).unwrap();
    let saved = ana.save().unwrap();
    let saved = saved.expose();
    for length in 0..saved.len() {
        assert!(SignalSessions::restore(&saved[..length]).is_err());
    }
    let longer = [saved, &[0]].concat();
    let newer = [&[2], &saved[1..]].concat();
    for damaged in [longer, newer] {
        assert!(SignalSessions::restore(&damaged).is_err());
    }
    let session = ana.restore_session(ana.identity(), b"nonsense");
    assert_eq!(session, Err(CryptoError::Invalid));
}
