// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Attacks on adding devices: only the main device adds one, and only one that joined (T24).

use crate::people::*;
use alkanet_crypto_core::{IdentitySigner, Moment, Random, Signer};
use alkanet_identity_core::{
    Account, Device, NotAdded, Own, Phrase, RENEW_AFTER, Refused, SavedAccount,
};

/// Gives a different key to every account that it creates.
struct Counting(u8);

impl Random for Counting {
    fn fill(&mut self, bytes: &mut [u8]) {
        self.0 = self.0.wrapping_add(1);
        bytes.fill(100 + self.0);
    }
}

fn own_with_phone() -> Own<Key> {
    let random = &mut Counting(0);
    let phrase = Phrase::create(random, &Checker);
    Own::create(phrase, &PHONE, Moment { now: NOW, random })
}

fn add(own: &mut Own<Key>, device: Key) -> Result<(), NotAdded> {
    let joined = join(own.id(), &device);
    own.add(
        joined,
        Moment {
            now: NOW + 1,
            random: &mut Counting(50),
        },
        &Checker,
    )
}

#[test]
fn the_main_device_adds_a_device_that_joined() {
    let mut own = own_with_phone();
    add(&mut own, LAPTOP).unwrap();
    assert_eq!(own.known().number, 2);
    let met = Account::meet(own.id().clone(), own.proof().clone(), NOW, &Checker).unwrap();
    assert_eq!(met.devices(NOW), identities(&[PHONE, LAPTOP]));
}

#[test]
fn a_sixth_device_a_device_twice_or_one_that_did_not_join_is_refused() {
    let mut own = own_with_phone();
    let before = own.proof().clone();
    assert_eq!(add(&mut own, PHONE), Err(NotAdded::Twice));
    let for_another_account = join(&EVIL.public(), &LAPTOP);
    let moment = Moment {
        now: NOW,
        random: &mut Counting(9),
    };
    assert_eq!(
        own.add(for_another_account, moment, &Checker),
        Err(NotAdded::NotSigned)
    );
    let pretender = Pretender {
        identity: LAPTOP,
        key: LAPTOP,
        held: EVIL,
    };
    let forged = Device::join(own.id(), &pretender, &pretender, &mut NotRandom);
    let moment = Moment {
        now: NOW,
        random: &mut Counting(9),
    };
    assert_eq!(own.add(forged, moment, &Checker), Err(NotAdded::NotSigned));
    assert_eq!(own.proof(), &before);
    for device in 10..14 {
        add(&mut own, Key(device)).unwrap();
    }
    let full = own.proof().clone();
    assert_eq!(full.list.devices.len(), 5);
    assert_eq!(add(&mut own, Key(14)), Err(NotAdded::Full));
    assert_eq!(own.proof(), &full);
}

#[test]
fn a_second_device_cannot_add_a_device_or_sign_a_list() {
    let mut own = own_with_phone();
    add(&mut own, LAPTOP).unwrap();
    let mut laptop = Own::<Key>::member(own.proof().clone(), LAPTOP.identity()).unwrap();
    assert!(!laptop.is_main());
    assert_eq!(add(&mut laptop, EVIL), Err(NotAdded::NotMain));
    let late = Moment {
        now: NOW + RENEW_AFTER * 9,
        random: &mut Counting(1),
    };
    assert!(!laptop.renew(late));
    assert!(
        laptop
            .introduce(&EVIL.public(), b"keys", &mut NotRandom)
            .is_none()
    );
    let saved = laptop.save();
    assert!(
        saved.recovery.expose().is_empty()
            && saved.phrase.expose().is_empty()
            && saved.main.expose().is_empty()
    );
    let saved = SavedAccount {
        recovery: saved.recovery.expose(),
        phrase: saved.phrase.expose(),
        main: saved.main.expose(),
        proof: &saved.proof[..],
    };
    let restored = Own::<Key>::restore(&saved, LAPTOP.identity(), &Checker).unwrap();
    assert!(!restored.is_main());
    assert_eq!(restored.proof(), own.proof());
    // The main device cannot be held without its keys, and a device that is not listed cannot hold it at all.
    assert!(Own::<Key>::member(own.proof().clone(), PHONE.identity()).is_err());
    assert!(Own::<Key>::restore(&saved, EVIL.identity(), &Checker).is_err());
}

#[test]
fn a_second_device_takes_only_newer_lists_of_its_own_account() {
    let mut own = own_with_phone();
    add(&mut own, LAPTOP).unwrap();
    let mut laptop = Own::<Key>::member(own.proof().clone(), LAPTOP.identity()).unwrap();
    let old = laptop.proof().clone();
    add(&mut own, Key(10)).unwrap();
    laptop
        .learn(own.proof().clone(), LAPTOP.identity(), NOW, &Checker)
        .unwrap();
    assert_eq!(laptop.proof(), own.proof());
    let refused = laptop.learn(old, LAPTOP.identity(), NOW, &Checker);
    assert_eq!(refused, Err(Refused::Old));
    let random = &mut Counting(70);
    let phrase = Phrase::create(random, &Checker);
    let other = Own::<Key>::create(phrase, &EVIL, Moment { now: NOW, random });
    let refused = laptop.learn(other.proof().clone(), LAPTOP.identity(), NOW, &Checker);
    assert_eq!(refused, Err(Refused::Invalid));
}
