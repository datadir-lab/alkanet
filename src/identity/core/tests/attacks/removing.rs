// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Attacks on removing devices: only the main device removes one, and only a valid, newer list tells a
//! device that it was removed (T31, T33).

use crate::people::*;
use alkanet_crypto_core::{IdentitySigner, Moment, Random};
use alkanet_identity_core::{Account, Learned, NotRemoved, Own, Refused};

/// Gives a different key to every account that it creates.
struct Counting(u8);

impl Random for Counting {
    fn fill(&mut self, bytes: &mut [u8]) {
        self.0 = self.0.wrapping_add(1);
        bytes.fill(100 + self.0);
    }
}

fn moment(now: u64, random: &mut Counting) -> Moment<'_> {
    Moment { now, random }
}

/// Phone (main), laptop and tablet of one account.
fn three_devices() -> Own<Key> {
    let mut own = Own::create(&PHONE, moment(NOW, &mut Counting(0)));
    for device in [LAPTOP, NEW_PHONE] {
        let joined = join(own.id(), &device);
        let added = own.add(joined, moment(NOW + 1, &mut Counting(50)), &Checker);
        added.expect("the device joined");
    }
    own
}

#[test]
fn the_main_device_removes_a_device_with_the_next_number() {
    let mut own = three_devices();
    own.remove(LAPTOP.identity(), moment(NOW + 2, &mut Counting(60)))
        .unwrap();
    assert_eq!(own.known().number, 4);
    assert_eq!(own.proof().list.issue.at, NOW + 2);
    let met = Account::meet(own.id().clone(), own.proof().clone(), NOW + 2, &Checker).unwrap();
    assert_eq!(met.devices(NOW + 2), identities(&[PHONE, NEW_PHONE]));
}

#[test]
fn the_main_device_itself_a_device_that_is_not_listed_or_a_second_device_cannot_remove() {
    let mut own = three_devices();
    let before = own.proof().clone();
    let removed = own.remove(PHONE.identity(), moment(NOW, &mut Counting(9)));
    assert_eq!(removed, Err(NotRemoved::Main));
    let removed = own.remove(EVIL.identity(), moment(NOW, &mut Counting(9)));
    assert_eq!(removed, Err(NotRemoved::NotListed));
    assert_eq!(own.proof(), &before);
    let mut laptop = Own::<Key>::member(before.clone(), LAPTOP.identity()).unwrap();
    let removed = laptop.remove(NEW_PHONE.identity(), moment(NOW, &mut Counting(9)));
    assert_eq!(removed, Err(NotRemoved::NotMain));
    assert_eq!(laptop.proof(), &before);
}

#[test]
fn a_removed_device_learns_it_only_from_a_valid_newer_list() {
    let mut own = three_devices();
    let mut laptop = Own::<Key>::member(own.proof().clone(), LAPTOP.identity()).unwrap();
    let mut tablet = Own::<Key>::member(own.proof().clone(), NEW_PHONE.identity()).unwrap();
    let old = own.proof().clone();
    own.remove(LAPTOP.identity(), moment(NOW + 2, &mut Counting(60)))
        .unwrap();
    // A forged removal: the list is changed without the main device's signature.
    let mut forged = old.clone();
    forged
        .list
        .devices
        .retain(|device| device.identity != LAPTOP.identity());
    forged.list.issue.number += 5;
    let learned = laptop.learn(forged, LAPTOP.identity(), NOW + 2, &Checker);
    assert_eq!(learned, Err(Refused::Invalid));
    // A replayed older list changes nothing.
    let learned = laptop.learn(old.clone(), LAPTOP.identity(), NOW + 2, &Checker);
    assert_eq!(learned, Err(Refused::Old));
    assert_eq!(laptop.proof(), &old);
    let learned = laptop.learn(own.proof().clone(), LAPTOP.identity(), NOW + 2, &Checker);
    assert_eq!(learned, Ok(Learned::Removed));
    assert_eq!(laptop.proof(), &old);
    let learned = tablet.learn(own.proof().clone(), NEW_PHONE.identity(), NOW + 2, &Checker);
    assert_eq!(learned, Ok(Learned::Kept));
    assert_eq!(tablet.proof(), own.proof());
    // The old list does not bring the laptop back on the tablet either (T31).
    let learned = tablet.learn(old, NEW_PHONE.identity(), NOW + 2, &Checker);
    assert_eq!(learned, Err(Refused::Old));
}

#[test]
fn a_contact_who_has_the_new_list_does_not_take_the_old_one_back() {
    let mut own = three_devices();
    let old = own.proof().clone();
    let mut contact = Account::meet(own.id().clone(), old.clone(), NOW, &Checker).unwrap();
    own.remove(LAPTOP.identity(), moment(NOW + 2, &mut Counting(60)))
        .unwrap();
    let news = contact
        .learn(own.proof().clone(), NOW + 2, &Checker)
        .unwrap();
    assert_eq!(news.removed, identities(&[LAPTOP]));
    assert_eq!(contact.learn(old, NOW + 3, &Checker), Err(Refused::Old));
    assert_eq!(contact.devices(NOW + 3), identities(&[PHONE, NEW_PHONE]));
}
