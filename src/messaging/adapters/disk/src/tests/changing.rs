// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Changing the passphrase, with a power failure at every possible moment. See ADR-0059.

use super::{open, states, story};
use crate::tests::fragile::Hardware;
use crate::tests::glass::{Glass, Seeded};
use crate::{ChangeError, Disk, OpenError};
use alkanet_crypto_core::{CryptoError, Identity, Vault};
use alkanet_messaging_core::{Records, Store};
use test_support::seeds::for_each_seed;

const OLD: u8 = 0;
const NEW: u8 = 1;

fn open_with(hardware: &Hardware, passphrase: u8) -> Result<(Disk<Glass>, Records), OpenError> {
    let random = Box::new(Seeded::new(2));
    Disk::open_in(Box::new(hardware.clone()), random, |locked| {
        Glass::unlock_with(passphrase, locked)
    })
}

/// A disk with the whole story saved.
fn saved(hardware: &Hardware) -> Disk<Glass> {
    let (mut disk, _) = open(hardware).unwrap();
    for changes in &story() {
        disk.save(changes).unwrap();
    }
    disk
}

fn change(disk: &mut Disk<Glass>, from: u8) -> Result<(), ChangeError> {
    disk.change(|locked| Glass::renew(locked, from, NEW), &mut |_, _| {})
}

#[test]
fn a_new_passphrase_opens_everything_and_the_old_one_nothing() {
    let hardware = Hardware::new(1, usize::MAX);
    let mut disk = saved(&hardware);
    let mut steps = Vec::new();
    disk.change(|locked| Glass::renew(locked, OLD, NEW), &mut |done, all| {
        steps.push((done, all));
    })
    .unwrap();
    assert_eq!(steps.first(), Some(&(0, 2)));
    assert_eq!(steps.last(), Some(&(2, 2)));
    assert!(!disk.vault.is_changing());
    disk.save(&story()[2]).unwrap();
    drop(disk);
    assert!(open_with(&hardware, OLD).is_err());
    let (disk, found) = open_with(&hardware, NEW).unwrap();
    let mut expected = states().last().cloned().unwrap();
    story()[2].apply(&mut expected);
    assert_eq!(found, expected);
    assert_eq!(hardware.bytes(true), None, "no copy is left");
    assert!(!disk.vault.is_changing());
}

#[test]
fn a_power_failure_during_a_change_keeps_everything_under_one_passphrase() {
    let expected = states().last().cloned().unwrap();
    for_each_seed(4, |seed| {
        for writes in 0.. {
            assert!(writes < 5_000, "the change ends");
            let hardware = Hardware::new(seed, usize::MAX);
            let mut disk = saved(&hardware);
            hardware.restart_after(writes);
            let finished = change(&mut disk, OLD).is_ok();
            let survived = !hardware.power_failed();
            drop(disk);
            hardware.restart();
            let opened = match open_with(&hardware, OLD) {
                Ok(old) => {
                    drop(old);
                    assert!(
                        open_with(&hardware, NEW).is_err(),
                        "{writes} writes: both open"
                    );
                    open_with(&hardware, OLD)
                }
                Err(_) => open_with(&hardware, NEW),
            };
            let (disk, found) = opened.unwrap_or_else(|_| panic!("{writes} writes: none opens"));
            assert_eq!(found, expected, "{writes} writes");
            assert!(!disk.vault.is_changing() && hardware.bytes(true).is_none());
            assert!(
                !Glass::unlock_with(NEW, hardware.keys().as_deref())
                    .is_ok_and(|vault| vault.is_changing())
            );
            if survived {
                assert!(finished);
                break;
            }
        }
    });
}

#[test]
fn a_wrong_passphrase_changes_nothing() {
    let hardware = Hardware::new(1, usize::MAX);
    let mut disk = saved(&hardware);
    let before = (hardware.keys(), hardware.bytes(false));
    let refused = change(&mut disk, 7);
    assert_eq!(refused, Err(ChangeError::Refused(CryptoError::Invalid)));
    assert_eq!((hardware.keys(), hardware.bytes(false)), before);
    assert_eq!(hardware.bytes(true), None);
}

#[test]
fn a_full_disk_keeps_the_old_passphrase_and_no_copy() {
    let hardware = Hardware::new(1, usize::MAX);
    let mut disk = saved(&hardware);
    let keys = hardware.keys();
    hardware.fill(1_000);
    assert!(matches!(
        change(&mut disk, OLD),
        Err(ChangeError::Failed(_))
    ));
    assert_eq!(hardware.keys(), keys);
    assert_eq!(hardware.bytes(true), None);
    hardware.fill(usize::MAX / 2);
    disk.save(&story()[2]).unwrap();
    drop(disk);
    assert!(open_with(&hardware, OLD).is_ok());
}

/// Pieces of pictures are read when they are shown (ADR-0054), so they must be found under the new keys too.
#[test]
fn a_piece_of_a_picture_is_read_after_a_new_passphrase() {
    use alkanet_messaging_core::{Changes, Place};
    let hardware = Hardware::new(1, usize::MAX);
    let mut disk = saved(&hardware);
    let piece = Place {
        chat: Some(super::ANA),
        key: vec![12, 0, 1, 0],
    };
    let mut changes = Changes::default();
    changes
        .records
        .insert(piece.clone(), Some(b"bytes".to_vec()));
    disk.save(&changes).unwrap();
    change(&mut disk, OLD).unwrap();
    assert_eq!(disk.read(&piece), Ok(Some(b"bytes".to_vec())));
    drop(disk);
    let (mut disk, found) = open_with(&hardware, NEW).unwrap();
    assert_eq!(found[&piece], Vec::<u8>::new(), "only its place in memory");
    assert_eq!(disk.read(&piece), Ok(Some(b"bytes".to_vec())));
}

#[test]
fn a_chat_whose_key_was_not_saved_yet_gets_a_new_key_too() {
    let hardware = Hardware::new(1, usize::MAX);
    let mut disk = saved(&hardware);
    let carla = Some(Identity([3; 33]));
    hardware.restart_after(0);
    assert!(disk.save(&super::change(carla, 1, Some(b"first"))).is_err());
    hardware.restart();
    change(&mut disk, OLD).unwrap();
    disk.save(&super::change(carla, 1, Some(b"second")))
        .unwrap();
    drop(disk);
    let (_, found) = open_with(&hardware, NEW).unwrap();
    let mut expected = states().last().cloned().unwrap();
    super::change(carla, 1, Some(b"second")).apply(&mut expected);
    assert_eq!(found, expected);
}
