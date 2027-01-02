// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Keys with which any number of people can start a session.

use alkanet_crypto_core::{CryptoError, Identity, IdentitySigner, Moment, Sessions};
use alkanet_crypto_signal::SignalSessions;

struct Seeded(test_support::random::Random);

impl alkanet_crypto_core::Random for Seeded {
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

struct Scene {
    random: Seeded,
    ana: SignalSessions,
    keys: Vec<u8>,
}

impl Scene {
    fn new(seed: u64) -> Self {
        let mut random = Seeded(test_support::random::Random::new(seed));
        let mut ana = SignalSessions::new(&mut random);
        let keys = ana.publish_reusable_keys(moment(&mut random));
        let keys = keys.expect("keys can be made");
        Self { random, ana, keys }
    }

    /// Someone new starts a session with Ana's keys.
    fn stranger(&mut self) -> (SignalSessions, Vec<u8>) {
        let mut stranger = SignalSessions::new(&mut self.random);
        let started = stranger.start(&self.keys, moment(&mut self.random));
        assert_eq!(started, Ok(self.ana.identity()));
        let hello = stranger.seal(self.ana.identity(), b"hello", moment(&mut self.random));
        (stranger, hello.expect("there is a session"))
    }

    fn open(&mut self, from: Option<Identity>, sealed: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let opened = self.ana.open(from, sealed, moment(&mut self.random))?;
        Ok(opened.1)
    }

    fn restart(&mut self) {
        let saved = self.ana.save().expect("keys can be saved");
        self.ana = SignalSessions::restore(saved.expose()).expect("we wrote it");
    }
}

#[test]
fn many_people_can_start_with_the_same_keys() {
    let mut scene = Scene::new(1);
    for _ in 0..5 {
        let (mut stranger, hello) = scene.stranger();
        assert_eq!(scene.open(None, &hello), Ok(b"hello".to_vec()));
        let sealed = scene
            .ana
            .seal(stranger.identity(), b"yes", moment(&mut scene.random));
        let from = Some(scene.ana.identity());
        let opened = stranger.open(from, &sealed.unwrap(), moment(&mut scene.random));
        assert_eq!(opened.map(|opened| opened.1), Ok(b"yes".to_vec()));
        scene.restart();
    }
}

/// A relay repeats a request that Ana has declined and forgotten.
#[test]
fn a_first_message_with_reusable_keys_counts_once() {
    let mut scene = Scene::new(2);
    let (stranger, hello) = scene.stranger();
    assert!(scene.open(None, &hello).is_ok());
    assert_eq!(scene.open(None, &hello), Err(CryptoError::Repeated));
    scene.ana.forget(stranger.identity());
    assert_eq!(scene.open(None, &hello), Err(CryptoError::Repeated));
    scene.restart();
    assert_eq!(scene.open(None, &hello), Err(CryptoError::Repeated));
}

/// Eve has Ben's identity, and starts a second session in his name where only he is expected.
#[test]
fn reusable_keys_start_no_second_session_in_a_chat() {
    let mut scene = Scene::new(3);
    let (ben, hello) = scene.stranger();
    assert!(scene.open(None, &hello).is_ok());
    let mut eve = SignalSessions::restore(ben.save().unwrap().expose()).unwrap();
    eve.start(&scene.keys, moment(&mut scene.random)).unwrap();
    let forged = eve.seal(scene.ana.identity(), b"it is me", moment(&mut scene.random));
    let forged = forged.unwrap();
    assert_eq!(
        scene.open(Some(ben.identity()), &forged),
        Err(CryptoError::Invalid)
    );
}

/// Eve recorded a request, and copies the device after the keys were replaced.
#[test]
fn withdrawn_reusable_keys_open_nothing_that_was_recorded() {
    let mut scene = Scene::new(4);
    let (_, recorded) = scene.stranger();
    scene.ana.withdraw_keys(&scene.keys);
    assert!(scene.open(None, &recorded).is_err());
    scene.restart();
    assert!(scene.open(None, &recorded).is_err());
}

#[test]
fn damaged_reusable_keys_are_refused() {
    let mut scene = Scene::new(5);
    let (_, hello) = scene.stranger();
    scene.open(None, &hello).unwrap();
    let saved = scene.ana.save().unwrap();
    let saved = saved.expose();
    for cut in [1, 20, 40, 60] {
        assert!(SignalSessions::restore(&saved[..saved.len() - cut]).is_err());
    }
}
