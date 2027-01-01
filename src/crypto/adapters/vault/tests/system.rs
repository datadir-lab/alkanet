// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A key from the keychain of the system opens the vault too. See ADR-0070.

use alkanet_crypto_core::{CryptoError, Vault};
use alkanet_crypto_vault::{Cost, PassphraseVault};
use test_support::random::Random;

const CHEAP: Cost = Cost {
    memory: 64,
    passes: 1,
    lanes: 4,
};
const PASSPHRASE: &str = "four dry herbs \u{1F33F}";
const SYSTEM: [u8; 32] = [9; 32];

struct Seeded(Random);

impl alkanet_crypto_core::Random for Seeded {
    fn fill(&mut self, bytes: &mut [u8]) {
        self.0.fill(bytes);
    }
}

fn new_vault(seed: u64) -> (PassphraseVault, Seeded) {
    let mut random = Seeded(Random::new(seed));
    let vault = PassphraseVault::create(PASSPHRASE, CHEAP, &mut random);
    (vault.expect("the passphrase is long enough"), random)
}

#[test]
fn a_slot_opens_the_same_drawers_as_the_passphrase() {
    let (mut vault, mut random) = new_vault(1);
    let chat = vault.add(&mut random);
    let sealed = vault.seal(chat, b"1", b"hello", &mut random).unwrap();
    let locked = vault.lock(&mut random).unwrap();
    let slot = vault.system_slot(&SYSTEM, &mut random).unwrap();
    let opened = PassphraseVault::unlock_with_system(&locked, &slot, &SYSTEM).unwrap();
    assert_eq!(opened.drawers(), vault.drawers());
    assert_eq!(opened.open(chat, b"1", &sealed).unwrap(), b"hello");
    let again = PassphraseVault::unlock(&opened.lock(&mut random).unwrap(), PASSPHRASE);
    assert!(
        again.is_ok(),
        "the passphrase still works after a lock from the slot"
    );
}

#[test]
fn a_wrong_key_another_file_or_a_damaged_slot_open_nothing() {
    let (vault, mut random) = new_vault(2);
    let locked = vault.lock(&mut random).unwrap();
    let slot = vault.system_slot(&SYSTEM, &mut random).unwrap();
    let refused = |locked: &[u8], slot: &[u8], key: &[u8; 32]| {
        PassphraseVault::unlock_with_system(locked, slot, key).err()
    };
    assert_eq!(
        refused(&locked, &slot, &[8; 32]),
        Some(CryptoError::Invalid)
    );
    let (other, mut other_random) = new_vault(3);
    let other_locked = other.lock(&mut other_random).unwrap();
    assert_eq!(
        refused(&other_locked, &slot, &SYSTEM),
        Some(CryptoError::Invalid)
    );
    let mut damaged = slot.clone();
    let last = damaged.len() - 1;
    damaged[last] ^= 1;
    assert_eq!(
        refused(&locked, &damaged, &SYSTEM),
        Some(CryptoError::Invalid)
    );
    assert_eq!(
        refused(&locked, &slot[..10], &SYSTEM),
        Some(CryptoError::Invalid)
    );
    assert_eq!(refused(&locked, &[], &SYSTEM), Some(CryptoError::Invalid));
}

#[test]
fn a_slot_from_before_a_passphrase_change_opens_nothing() {
    let (vault, mut random) = new_vault(4);
    let slot = vault.system_slot(&SYSTEM, &mut random).unwrap();
    let mut renewed = vault.renew("a new passphrase", CHEAP, &mut random).unwrap();
    let changing = renewed.lock(&mut random).unwrap();
    let refused = PassphraseVault::unlock_with_system(&changing, &slot, &SYSTEM).err();
    assert_eq!(refused, Some(CryptoError::Invalid), "while it changes");
    renewed.finish_change();
    let changed = renewed.lock(&mut random).unwrap();
    let refused = PassphraseVault::unlock_with_system(&changed, &slot, &SYSTEM).err();
    assert_eq!(refused, Some(CryptoError::Invalid), "after it changed");
    let new_slot = renewed.system_slot(&SYSTEM, &mut random).unwrap();
    assert!(PassphraseVault::unlock_with_system(&changing, &new_slot, &SYSTEM).is_ok());
    assert!(PassphraseVault::unlock_with_system(&changed, &new_slot, &SYSTEM).is_ok());
}
