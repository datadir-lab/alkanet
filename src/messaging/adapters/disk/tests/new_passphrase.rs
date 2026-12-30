// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A new passphrase with the real vault: what an old key file still opens. See ADR-0055.

use alkanet_crypto_core::{CryptoError, Identity, Vault};
use alkanet_crypto_vault::{Cost, PassphraseVault};
use alkanet_messaging_core::{Changes, Place, Records, Store};
use alkanet_messaging_disk::{ChangeError, Disk};
use std::path::{Path, PathBuf};
use std::time::Instant;
use test_support::random::Random;

/// Fast enough for tests, and far too weak for people.
const CHEAP: Cost = Cost {
    memory: 64,
    passes: 1,
    lanes: 4,
};
const OLD: &str = "four dry herbs";
const NEW: &str = "five wet stones";

struct Seeded(Random);

impl alkanet_crypto_core::Random for Seeded {
    fn fill(&mut self, bytes: &mut [u8]) {
        self.0.fill(bytes);
    }
}

const fn seeded() -> Seeded {
    Seeded(Random::new(1))
}

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("alkanet-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

fn open(
    folder: &Path,
    passphrase: &str,
    cost: Cost,
) -> Result<(Disk<PassphraseVault>, Records), alkanet_messaging_disk::OpenError> {
    Disk::open(folder, Box::new(seeded()), |locked| match locked {
        Some(locked) => PassphraseVault::unlock(locked, passphrase),
        None => PassphraseVault::create(passphrase, cost, &mut seeded()),
    })
}

fn change(disk: &mut Disk<PassphraseVault>, old: &str, cost: Cost) -> Result<(), ChangeError> {
    let renew =
        |locked: &[u8]| PassphraseVault::unlock(locked, old)?.renew(NEW, cost, &mut seeded());
    disk.change(renew, &mut |_, _| {})
}

/// Records in the device drawer and in three chats, some of them changed or deleted later.
fn records(messages: u16, pictures: u16, picture: usize) -> Vec<Changes> {
    let mut all = Vec::new();
    let mut put = |chat: Option<u8>, key: u16, value: Option<Vec<u8>>| {
        let mut changes = Changes::default();
        let chat = chat.map(|chat| Identity([chat; 33]));
        let place = Place {
            chat,
            key: key.to_be_bytes().to_vec(),
        };
        changes.records.insert(place, value);
        all.push(changes);
    };
    put(None, 0, Some(b"profile".to_vec()));
    for number in 0..messages {
        put(Some(1 + (number % 3) as u8), number, Some(vec![7; 200]));
    }
    for number in 0..pictures {
        put(Some(1), 50_000 + number, Some(vec![9; picture]));
    }
    put(Some(2), 1, Some(b"changed".to_vec()));
    put(Some(3), 2, None);
    all
}

/// How many rows these keys open anywhere in the file: a drawer name, then a sealed content.
fn openable(vault: &PassphraseVault, file: &[u8]) -> usize {
    let drawers = vault.drawers();
    let mut found = 0;
    for at in 0..file.len().saturating_sub(16) {
        let name = &file[at..at + 16];
        let Some(drawer) = drawers.iter().find(|drawer| drawer.0 == name) else {
            continue;
        };
        let sealed = &file[at + 16..];
        // A random nonce is never all zero, and empty pages are.
        if sealed.len() < 12 || sealed[..12].iter().all(|byte| *byte == 0) {
            continue;
        }
        for number in 0_u64..16 {
            for steps in 1..=4 {
                let length = (12 + steps * 256 + 16).min(sealed.len());
                let place = number.to_be_bytes();
                found += usize::from(vault.open(*drawer, &place, &sealed[..length]).is_ok());
            }
        }
    }
    found
}

#[test]
fn an_old_key_file_opens_nothing_after_a_new_passphrase() {
    let folder = folder("new-passphrase");
    let (mut disk, _) = open(&folder, OLD, CHEAP).unwrap();
    for changes in records(10, 0, 0) {
        disk.save(&changes).unwrap();
    }
    let old_keys = std::fs::read(folder.join("keys")).unwrap();
    let old_vault = PassphraseVault::unlock(&old_keys, OLD).unwrap();
    let database = || std::fs::read(folder.join("chats.redb")).unwrap();
    assert!(
        openable(&old_vault, &database()) >= 10,
        "the search finds rows"
    );
    let (_, expected) = {
        drop(disk);
        open(&folder, OLD, CHEAP).unwrap()
    };
    let (mut disk, _) = open(&folder, OLD, CHEAP).unwrap();
    change(&mut disk, OLD, CHEAP).unwrap();
    drop(disk);
    let keys = std::fs::read(folder.join("keys")).unwrap();
    assert_eq!(
        PassphraseVault::unlock(&keys, OLD).err(),
        Some(CryptoError::Invalid)
    );
    assert_eq!(
        openable(&old_vault, &database()),
        0,
        "no old ciphertext is left"
    );
    let (_, found) = open(&folder, NEW, CHEAP).unwrap();
    assert_eq!(found, expected);
    assert!(!folder.join("chats.redb.next").exists());
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_wrong_or_short_passphrase_writes_nothing() {
    let folder = folder("wrong-passphrase");
    let (mut disk, _) = open(&folder, OLD, CHEAP).unwrap();
    disk.save(&records(3, 0, 0)[1]).unwrap();
    let bytes = || {
        let read = |name| std::fs::read(folder.join(name)).unwrap();
        (read("keys"), read("chats.redb"))
    };
    let before = bytes();
    let wrong = change(&mut disk, "four dry herbz", CHEAP);
    assert_eq!(wrong, Err(ChangeError::Refused(CryptoError::Invalid)));
    let short = disk.change(
        |locked| PassphraseVault::unlock(locked, OLD)?.renew("short", CHEAP, &mut seeded()),
        &mut |_, _| {},
    );
    assert_eq!(
        short,
        Err(ChangeError::Refused(CryptoError::ShortPassphrase))
    );
    assert_eq!(bytes(), before);
    drop(disk);
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Measures a change of a store with 10,000 messages and 50 pictures, at the real cost. Run it with
/// `cargo test --release -p alkanet-messaging-disk -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, which takes seconds"]
fn a_change_of_a_large_store_is_measured() {
    let folder = folder("large-change");
    let (mut disk, _) = open(&folder, OLD, Cost::STANDARD).unwrap();
    let mut all = Changes::default();
    for changes in records(10_000, 50, 1 << 20) {
        all.records.extend(changes.records);
    }
    disk.save(&all).unwrap();
    let size = std::fs::metadata(folder.join("chats.redb")).unwrap().len();
    let started = Instant::now();
    change(&mut disk, OLD, Cost::STANDARD).unwrap();
    let took = started.elapsed();
    println!("{} MB changed in {:.2} s", size >> 20, took.as_secs_f64());
    drop(disk);
    std::fs::remove_dir_all(&folder).unwrap();
}
