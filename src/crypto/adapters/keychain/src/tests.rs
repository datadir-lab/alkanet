// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

use super::{Keychain, KeychainError, SERVICE, account};
use keyring_core::{Entry, Error, mock};

const NAME: [u8; 16] = [7; 16];
const KEY: [u8; 32] = [42; 32];

#[test]
fn a_stored_key_is_loaded_and_deleted() {
    let keychain = Keychain::in_memory();
    assert_eq!(keychain.load(&NAME), Err(KeychainError::Missing));
    keychain.store(&NAME, &KEY).unwrap();
    assert_eq!(*keychain.load(&NAME).unwrap(), KEY);
    assert_eq!(
        keychain.load(&[8; 16]),
        Err(KeychainError::Missing),
        "another name"
    );
    keychain.store(&NAME, &[1; 32]).unwrap();
    assert_eq!(*keychain.load(&NAME).unwrap(), [1; 32], "replaced");
    keychain.delete(&NAME).unwrap();
    assert_eq!(keychain.load(&NAME), Err(KeychainError::Missing));
    keychain.delete(&NAME).unwrap();
    assert_eq!(keychain.loads(), 5);
}

/// The next call to the entry fails with this error.
fn fail_next(keychain: &Keychain, error: Error) {
    let entry = Entry::new_in_store(&keychain.store, SERVICE, &account(&NAME)).unwrap();
    let mock: &mock::Cred = entry.as_any().downcast_ref().unwrap();
    mock.set_error(error);
}

#[test]
fn a_refused_access_says_nothing_about_the_entry() {
    let keychain = Keychain::in_memory();
    keychain.store(&NAME, &KEY).unwrap();
    fail_next(&keychain, Error::NoStorageAccess("locked".into()));
    assert_eq!(keychain.load(&NAME), Err(KeychainError::Refused));
    fail_next(&keychain, Error::NoStorageAccess("denied".into()));
    assert_eq!(keychain.delete(&NAME), Err(KeychainError::Refused));
    fail_next(&keychain, Error::PlatformFailure("broken".into()));
    assert_eq!(keychain.store(&NAME, &KEY), Err(KeychainError::Failed));
    assert_eq!(*keychain.load(&NAME).unwrap(), KEY, "nothing was lost");
    let shown = format!("{:?}", KeychainError::Refused);
    assert!(!shown.contains("0707") && !shown.contains(SERVICE));
}

#[test]
fn an_entry_of_another_size_is_no_key() {
    let keychain = Keychain::in_memory();
    let entry = Entry::new_in_store(&keychain.store, SERVICE, &account(&NAME)).unwrap();
    entry.set_secret(&[1; 31]).unwrap();
    assert_eq!(keychain.load(&NAME), Err(KeychainError::Failed));
}

/// Needs a keychain, and may ask the person. Run it with `--ignored` on a computer with one.
#[test]
#[ignore = "needs the keychain of a real computer"]
fn the_keychain_of_this_computer_keeps_a_key() {
    let keychain = Keychain::of_this_computer().expect("a keychain on this computer");
    let name = [0xA1; 16];
    keychain.store(&name, &KEY).unwrap();
    assert_eq!(*keychain.load(&name).unwrap(), KEY);
    keychain.delete(&name).unwrap();
    assert_eq!(keychain.load(&name), Err(KeychainError::Missing));
}
