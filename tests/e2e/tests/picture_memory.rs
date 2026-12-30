// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Measures what opening saved chats with many pictures costs: memory and time. It runs only on request, because
//! it writes 288 MB (ADR-0033, ADR-0054):
//!
//! `cargo test --release --package e2e-tests --test picture_memory -- --ignored --nocapture`

use alkanet_crypto_core::{Identity, Random};
use alkanet_crypto_signal::SystemRandom;
use alkanet_crypto_vault::{Cost, PassphraseVault};
use alkanet_messaging_core::{Changes, Place, Store};
use alkanet_messaging_disk::Disk;
use std::path::Path;
use std::time::Instant;

const PICTURES: u16 = 300;
const PIECES: u8 = 16;
const PIECE: usize = 60_000;
/// Only the time of opening rows counts, not that of the passphrase.
const CHEAP: Cost = Cost {
    memory: 64,
    passes: 1,
    lanes: 4,
};

fn open(folder: &Path) -> (Disk<PassphraseVault>, usize, f64) {
    let started = Instant::now();
    let opened = Disk::open(folder, Box::new(SystemRandom), |locked| match locked {
        Some(locked) => PassphraseVault::unlock(locked, "measured passphrase"),
        None => PassphraseVault::create("measured passphrase", CHEAP, &mut SystemRandom),
    });
    let seconds = started.elapsed().as_secs_f64();
    let (disk, records) = opened.expect("the folder can be opened");
    let kept = records.values().map(Vec::len).sum();
    (disk, kept, seconds)
}

/// A piece of a picture, as the client names it: kind 12, the position of its message, its number.
fn piece(chat: Identity, picture: u16, number: u8) -> Place {
    let [high, low] = picture.to_be_bytes();
    let key = vec![12, 1, high, low, number];
    Place {
        chat: Some(chat),
        key,
    }
}

#[test]
#[ignore = "a measurement that writes 288 MB, run on request"]
fn opening_three_hundred_large_pictures() {
    let folder = std::env::temp_dir().join(format!("alkanet-measure-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let chat = Identity([2; 33]);
    let (mut disk, _, _) = open(&folder);
    let mut bytes = vec![0; PIECE];
    for picture in 0..PICTURES {
        let mut changes = Changes::default();
        for number in 0..PIECES {
            SystemRandom.fill(&mut bytes);
            changes
                .records
                .insert(piece(chat, picture, number), Some(bytes.clone()));
        }
        disk.save(&changes).expect("the disk has space");
    }
    drop(disk);
    let before = resident();
    let (disk, kept, seconds) = open(&folder);
    let grown = resident().saturating_sub(before) / 1_000;
    println!("Opened {PICTURES} pictures of 960 kB in {seconds:.2} s.");
    println!("Records kept {kept} bytes; memory grew by {grown} MB.");
    drop(disk);
    std::fs::remove_dir_all(&folder).expect("it can be deleted");
}

/// Memory in use, in kB, as Linux tells. 0 elsewhere.
fn resident() -> usize {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = status.lines().find(|line| line.starts_with("VmRSS:"));
    let number = line.and_then(|line| line.split_whitespace().nth(1));
    number.and_then(|number| number.parse().ok()).unwrap_or(0)
}
