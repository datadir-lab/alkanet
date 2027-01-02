// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Accounts that are damaged or exchanged on the disk.

use crate::people::*;
use crate::plain::{Counter, Plain};
use alkanet_crypto_core::{Moment, Sessions};
use alkanet_messaging_core::{Client, Damaged, Given, Place, Records, Standing};

/// Otherwise a lost record would quietly give everyone a new account.
#[test]
fn a_missing_or_foreign_account_is_damage_and_not_a_new_start() {
    let (ana, ben) = ana_and_ben();
    let saved = ben.client.everything().unwrap();
    let foreign = ana.client.everything().unwrap();
    let restore = |saved: &Records| {
        let moment = Moment {
            now: 1,
            random: &mut Counter(0),
        };
        Client::<Plain>::restore(saved, moment).map(|client| client.is_some())
    };
    assert_eq!(restore(&saved), Ok(true));
    for kind in [8, 9] {
        let place = Place {
            chat: None,
            key: vec![kind],
        };
        let mut without = saved.clone();
        without.remove(&place).expect("it was saved");
        assert_eq!(restore(&without), Err(Damaged));
        let mut mixed = saved.clone();
        mixed.insert(place.clone(), foreign[&place].clone());
        assert_eq!(restore(&mixed), Err(Damaged));
    }
}

#[test]
fn restoring_checks_the_identity_too() {
    let ana = Someone::new(ANA);
    let mut saved = ana.client.everything().unwrap();
    let place = Place {
        chat: None,
        key: vec![2],
    };
    let other = Plain::new(EVE).save().unwrap();
    let length = saved[&place].len() - other.len();
    let mut keys = saved[&place][..length].to_vec();
    keys.extend(other);
    saved.insert(place, keys);
    let moment = Moment {
        now: 1,
        random: &mut Counter(0),
    };
    assert!(Client::<Plain>::restore(&saved, moment).is_err());
}

/// Both parts of the other account fit together, and it lists this very device.
#[test]
fn an_exchanged_account_is_noticed_even_if_it_fits_the_device() {
    let mut saved = Someone::new(ANA).client.everything().unwrap();
    let other = Someone::with_random(ANA, 9_000);
    let other = other.client.everything().unwrap();
    for (place, value) in other {
        if matches!(place.key[0], 8 | 9) {
            saved.insert(place, value);
        }
    }
    let moment = Moment {
        now: 1,
        random: &mut Counter(0),
    };
    assert!(Client::<Plain>::restore(&saved, moment).is_err());
}

/// Nobody loses a contact by updating. Unused invites from before had no end, and stop working.
/// What a contact says about device lists, with no lines: their list, when ours was shown, and the count.
const LISTS: usize = 8 + 8 + 8 + 8;
/// What own devices share about a chat, which came last: when we met, four empty versions, nothing unshared, no
/// read, early or reading IDs.
const SHARED: usize = 8 + 4 * 2 + 1 + 8 + 8 + 8;
/// Which list of ours the contact named, which came after that.
const YOURS: usize = 8 + 8;
/// Everything else that was added to a contact since then.
const BEFORE_LISTS: usize =
    4 + 4 + 1 + (1 + 8 + 4) + (1 + 4 + 8) + (1 + 8 + 8) + 1 + 8 + 1 + (1 + 1 + 8) + PICTURES;
/// Whether we know which picture they have, its version and when, and whether it changed.
const PICTURES: usize = 1 + 8 + 8 + 1;

#[test]
fn contacts_from_before_people_had_to_agree_stay_contacts() {
    let (mut ana, mut ben) = ana_and_ben();
    ana.invite_for("Eve");
    ana.restart(|saved| {
        for (place, value) in saved {
            let added = match (place.key[0], place.chat) {
                // An empty name, no keys, no check, no receipts that wait, no names with a time, no introductions,
                // no answer that we wait for, how many messages we have seen, no labels, no wishes, no pictures,
                // nothing about device lists, no calls and nothing that own devices share.
                (3, Some(_)) => BEFORE_LISTS + LISTS + 1 + SHARED + YOURS,
                // The end, the name, whether it is spoiled, and who introduced them.
                (5, None) => 8 + 4 + "Eve".len() + 1 + 1,
                _ => 0,
            };
            value.truncate(value.len() - added);
        }
    });
    assert_eq!(ana.standing(BEN), Some(Standing::Confirmed));
    let told = &ana.client.contacts()[&BEN].told;
    assert_eq!(*told, None, "we do not claim to know");
    ben.write(ANA, "still here").unwrap();
    assert_eq!(ana.client.contacts()[&BEN].unread(), 0);
    ana.exchange(ben.exchange(Vec::new()));
    assert_eq!(ana.texts(BEN), ["still here"]);
    assert_eq!(ana.client.contacts()[&BEN].unread(), 1);
    assert_eq!(ana.client.open_invites(), []);
}

/// Nobody can tell which of our pictures a contact from before has, see ADR-0062.
#[test]
fn contacts_and_profiles_from_before_pictures_have_none() {
    let (mut ana, _) = ana_and_ben();
    ana.client.set_picture(None).unwrap();
    ana.restart(|saved| {
        for (place, value) in saved {
            let added = match (place.key[0], place.chat) {
                // The pictures, and nothing about device lists, calls or own devices, which came later.
                (3, Some(_)) => PICTURES + LISTS + 1 + SHARED + YOURS,
                // The picture, no deleted chats and nothing that waits for own devices.
                (1, None) => 8 + 4 + 8 + 8,
                _ => 0,
            };
            value.truncate(value.len() - added);
        }
    });
    let contact = &ana.client.contacts()[&BEN];
    assert_eq!(
        (contact.given_picture, contact.portrait),
        (Given::Unknown, None)
    );
    assert_eq!(
        (ana.client.picture(), ana.client.picture_version()),
        (None, 0)
    );
}

/// A chat saved before own devices shared its state reads with empty versions, and still shares from then on.
#[test]
fn contacts_saved_before_own_devices_shared_them_read_with_empty_versions() {
    let (mut ana, _) = ana_and_ben();
    ana.client.mark_read(BEN).unwrap();
    ana.restart(|saved| {
        for (place, value) in saved {
            let added = match (place.key[0], place.chat) {
                (3, Some(_)) => SHARED + YOURS,
                (1, None) => 8 + 8,
                _ => 0,
            };
            value.truncate(value.len() - added);
        }
    });
    assert_eq!(ana.standing(BEN), Some(Standing::Confirmed));
    assert_eq!(ana.client.contacts()[&BEN].unread(), 0);
    ana.client.name_contact(BEN, "Benjamin").unwrap();
    ana.restart(|_| {});
    assert_eq!(ana.client.contacts()[&BEN].name, "Benjamin");
}
