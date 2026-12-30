// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Saving with a power failure at every possible moment.

mod accounts;
mod changing;
mod fragile;
mod glass;
mod pieces;

use crate::{Disk, OpenError, exists};
use alkanet_crypto_core::{CryptoError, Drawer, Identity, Vault};
use alkanet_messaging_core::{Changes, Place, Records, Store};
use fragile::Hardware;
use glass::{Glass, Seeded};
use test_support::seeds::for_each_seed;

const ANA: Identity = Identity([1; 33]);
const BEN: Identity = Identity([2; 33]);

fn place(chat: Option<Identity>, key: u8) -> Place {
    Place {
        chat,
        key: vec![key],
    }
}

fn change(chat: Option<Identity>, key: u8, value: Option<&[u8]>) -> Changes {
    let mut changes = Changes::default();
    changes
        .records
        .insert(place(chat, key), value.map(<[u8]>::to_vec));
    changes
}

fn forget(chat: Identity) -> Changes {
    Changes {
        forgotten: vec![chat],
        ..Changes::default()
    }
}

/// What a device could save, step by step.
fn story() -> Vec<Changes> {
    let mut first = change(None, 1, Some(b"profile"));
    first
        .records
        .insert(place(None, 2), Some(b"identity".to_vec()));
    // Someone uses an invite: it moves from the device to a new chat.
    let mut used = change(Some(BEN), 3, Some(b"contact"));
    used.records.insert(place(None, 2), None);
    let mut again = forget(ANA);
    again
        .records
        .insert(place(Some(ANA), 9), Some(b"new".to_vec()));
    vec![
        first,
        change(Some(ANA), 3, Some(b"contact")),
        change(Some(ANA), 4, Some(&[7; 5_000])),
        used,
        change(Some(ANA), 3, Some(b"changed")),
        change(Some(ANA), 4, None),
        again,
        forget(BEN),
        change(None, 1, Some(b"other profile")),
    ]
}

/// Opens the disk and saves the story from step `from`, until the power fails. Returns the steps done.
fn live(hardware: &Hardware, from: usize) -> Result<usize, OpenError> {
    let (mut disk, _) = open(hardware)?;
    let mut done = from;
    for changes in &story()[from..] {
        if disk.save(changes).is_err() {
            break;
        }
        done += 1;
    }
    Ok(done)
}

fn open(hardware: &Hardware) -> Result<(Disk<Glass>, Records), OpenError> {
    Disk::open_in(
        Box::new(hardware.clone()),
        Box::new(Seeded::new(1)),
        Glass::unlock,
    )
}

/// Everything that is saved after each number of steps.
fn states() -> Vec<Records> {
    let mut states = vec![Records::new()];
    for changes in story() {
        let mut next = states.last().cloned().unwrap_or_default();
        changes.apply(&mut next);
        states.push(next);
    }
    states
}

#[test]
fn a_power_failure_at_any_moment_loses_nothing_that_was_saved() {
    let states = states();
    for_each_seed(4, |seed| {
        for writes in 0.. {
            assert!(writes < 5_000, "the story ends");
            let hardware = Hardware::new(seed, writes);
            let done = live(&hardware, 0).unwrap_or(0);
            let survived = !hardware.power_failed();
            hardware.restart();
            let (_, found) = open(&hardware).expect("it opens after a power failure");
            let mut allowed = vec![states[done].clone()];
            if let Some(changes) = story().get(done) {
                // The interrupted step may be complete, or only have forgotten its chat.
                let mut partly = states[done].clone();
                let forgotten = changes.forgotten.clone();
                let only = Changes {
                    forgotten,
                    ..Changes::default()
                };
                only.apply(&mut partly);
                allowed.extend([partly, states[done + 1].clone()]);
            }
            assert!(allowed.contains(&found), "{writes} writes, {done} steps");
            if survived {
                assert_eq!(done, story().len());
                break;
            }
        }
    });
}

#[test]
fn a_forgotten_chat_has_no_key_and_no_rows() {
    let hardware = Hardware::new(1, usize::MAX);
    let (mut disk, _) = open(&hardware).unwrap();
    for changes in &story()[..4] {
        disk.save(changes).unwrap();
    }
    let keys = disk.vault.drawers();
    disk.save(&forget(ANA)).unwrap();
    drop(disk);
    let (disk, found) = open(&hardware).unwrap();
    assert!(found.keys().all(|place| place.chat != Some(ANA)));
    assert!(disk.dead.is_empty(), "its rows are deleted too");
    assert_eq!((keys.len(), disk.vault.drawers().len()), (3, 2));
}

#[test]
fn a_changed_database_is_not_opened() {
    let hardware = Hardware::new(1, usize::MAX);
    let (mut disk, _) = open(&hardware).unwrap();
    disk.save(&story()[0]).unwrap();
    let row = [Drawer::DEVICE.0.as_slice(), b"nonsense"].concat();
    disk.write(&[(0, row)]).unwrap();
    drop(disk);
    assert_eq!(open(&hardware).err(), Some(OpenError::Damaged));
}

#[test]
fn lost_files_are_noticed() {
    for lose in [Hardware::lose_keys, Hardware::lose_database] {
        let hardware = Hardware::new(1, usize::MAX);
        assert_eq!(live(&hardware, 0), Ok(story().len()));
        lose(&hardware);
        assert_eq!(open(&hardware).err(), Some(OpenError::Damaged));
    }
}

#[test]
fn real_files_work_and_open_only_once() {
    let folder = std::env::temp_dir().join(format!("alkanet-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let start = || Disk::open(&folder, Box::new(Seeded::new(1)), Glass::unlock);
    assert!(!exists(&folder));
    let (mut disk, found) = start().unwrap();
    assert!(found.is_empty() && exists(&folder));
    disk.save(&story()[0]).unwrap();
    disk.save(&story()[1]).unwrap();
    assert_eq!(start().err(), Some(OpenError::InUse));
    drop(disk);
    let (disk, found) = start().unwrap();
    assert_eq!(found, states()[2]);
    drop(disk);
    let refused = Disk::open(&folder, Box::new(Seeded::new(1)), |_| {
        Err::<Glass, _>(CryptoError::Invalid)
    });
    assert_eq!(refused.err(), Some(OpenError::Locked(CryptoError::Invalid)));
    std::fs::remove_dir_all(&folder).unwrap();
}
