// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What a vault promises.

use alkanet_crypto_core::{CryptoError, Drawer, Vault};
use alkanet_crypto_vault::{Cost, PassphraseVault};
use test_support::random::Random;

/// Fast enough for tests, and far too weak for people.
const CHEAP: Cost = Cost {
    memory: 64,
    passes: 1,
    lanes: 4,
};
const PASSPHRASE: &str = "four dry herbs \u{1F33F}";

struct Seeded(Random);

impl alkanet_crypto_core::Random for Seeded {
    fn fill(&mut self, bytes: &mut [u8]) {
        self.0.fill(bytes);
    }
}

fn vault() -> (PassphraseVault, Seeded) {
    let mut random = Seeded(Random::new(1));
    let vault = PassphraseVault::create(PASSPHRASE, CHEAP, &mut random);
    (vault.expect("the passphrase is long enough"), random)
}

fn unlock(locked: &[u8], passphrase: &str) -> Result<PassphraseVault, CryptoError> {
    PassphraseVault::unlock(locked, passphrase)
}

#[test]
fn the_passphrase_brings_everything_back() {
    let (mut vault, mut random) = vault();
    let chat = vault.add(&mut random);
    let sealed = vault.seal(chat, b"1", b"hello", &mut random).unwrap();
    let locked = vault.lock(&mut random).unwrap();
    let again = unlock(&locked, PASSPHRASE).unwrap();
    assert_eq!(again.drawers(), [Drawer::DEVICE, chat]);
    assert_eq!(again.open(chat, b"1", &sealed).unwrap(), b"hello");
}

#[test]
fn a_wrong_passphrase_opens_nothing() {
    let (vault, mut random) = vault();
    let locked = vault.lock(&mut random).unwrap();
    for wrong in ["", "four dry herbs", "Four dry herbs \u{1F33F}"] {
        assert_eq!(unlock(&locked, wrong).err(), Some(CryptoError::Invalid));
    }
}

#[test]
fn a_short_passphrase_is_refused() {
    let mut random = Seeded(Random::new(1));
    for (passphrase, works) in [("", false), ("elevenchars", false), ("twelve chars", true)] {
        let vault = PassphraseVault::create(passphrase, CHEAP, &mut random);
        let refused = (!works).then_some(CryptoError::ShortPassphrase);
        assert_eq!(vault.err(), refused, "{passphrase}");
    }
}

#[test]
fn any_change_to_the_locked_keys_is_noticed() {
    let (vault, mut random) = vault();
    let locked = vault.lock(&mut random).unwrap();
    for position in 0..locked.len() {
        let mut changed = locked.clone();
        changed[position] ^= 1;
        assert!(unlock(&changed, PASSPHRASE).is_err(), "byte {position}");
        assert!(unlock(&locked[..position], PASSPHRASE).is_err());
    }
}

#[test]
fn an_absurd_cost_is_refused_at_once() {
    let (vault, mut random) = vault();
    let mut locked = vault.lock(&mut random).unwrap();
    locked[17..21].fill(0xFF);
    assert_eq!(
        unlock(&locked, PASSPHRASE).err(),
        Some(CryptoError::Invalid)
    );
}

#[test]
fn content_cannot_be_moved_changed_or_swapped() {
    let (mut vault, mut random) = vault();
    let (ana, ben) = (vault.add(&mut random), vault.add(&mut random));
    let sealed = vault.seal(ana, b"1", b"hello", &mut random).unwrap();
    let again = vault.seal(ana, b"1", b"hello", &mut random).unwrap();
    assert_ne!(sealed, again, "equal contents look different");
    let mut changed = sealed.clone();
    changed[20] ^= 1;
    for (drawer, place, sealed) in [
        (ben, b"1", &sealed),
        (ana, b"2", &sealed),
        (ana, b"1", &changed),
        (ana, b"1", &sealed[..11].to_vec()),
        (Drawer([9; 16]), b"1", &sealed),
    ] {
        let opened = vault.open(drawer, place, sealed);
        assert_eq!(opened, Err(CryptoError::Invalid));
    }
}

#[test]
fn a_removed_key_is_gone() {
    let (mut vault, mut random) = vault();
    let (ana, ben) = (vault.add(&mut random), vault.add(&mut random));
    let from_ana = vault.seal(ana, b"1", b"hello", &mut random).unwrap();
    let from_ben = vault.seal(ben, b"1", b"hello", &mut random).unwrap();
    vault.remove(ana);
    vault.remove(Drawer::DEVICE);
    let locked = vault.lock(&mut random).unwrap();
    let again = unlock(&locked, PASSPHRASE).unwrap();
    for vault in [&vault, &again] {
        assert_eq!(vault.drawers(), [Drawer::DEVICE, ben]);
        assert!(vault.open(ana, b"1", &from_ana).is_err());
        assert_eq!(vault.open(ben, b"1", &from_ben).unwrap(), b"hello");
    }
}

/// Made by another implementation: Argon2id and AES-GCM-SIV of Python's `cryptography` 51.0.1.
const KEYS_FROM_ELSEWHERE: &str = "\
    01070707070707070707070707070707070000004000000001000000040808080808080808080808\
    08e15e74973710b2e578307676aa40a0045e42a03e9333962ecaeb11e8d3c3a71f42b6d771b84e29\
    d6365f914ed135e90468f171fe2f60ce495bb305a53f8f7a3d04ff1d440b20a7d8bec5f1eb771d93\
    e96b5349ffd1f6e5b4f7a7d804b39bf5a52cef6d24f5301104e80b99dbeaf7f128";
const CONTENT_FROM_ELSEWHERE: &str = "\
    0808080808080808080808080c62a7b85e1c73d40ddbfd6d7241c8e0497613456d";

fn bytes(hex: &str) -> Vec<u8> {
    let digits: Vec<_> = hex.chars().filter_map(|digit| digit.to_digit(16)).collect();
    let pairs = digits.chunks(2).map(|pair| pair[0] * 16 + pair[1]);
    pairs
        .map(|byte| u8::try_from(byte).expect("two digits fit"))
        .collect()
}

#[test]
fn another_implementation_agrees() {
    let vault = unlock(&bytes(KEYS_FROM_ELSEWHERE), PASSPHRASE).unwrap();
    let chat = Drawer([5; 16]);
    assert_eq!(vault.drawers(), [Drawer::DEVICE, chat]);
    let content = vault.open(chat, b"1", &bytes(CONTENT_FROM_ELSEWHERE));
    assert_eq!(content.unwrap(), b"hello");
}
