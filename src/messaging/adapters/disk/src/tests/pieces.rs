// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The pieces of pictures stay on the disk until they are read. See ADR-0054.

use super::{ANA, forget, open, place};
use crate::tests::fragile::Hardware;
use alkanet_messaging_core::{Changes, Place, Store};

const PICTURES: u16 = 300;

/// A piece of a picture, as the client names it: kind 12, the position of its message, its number.
fn piece(picture: u16, number: u8) -> Place {
    let [high, low] = picture.to_be_bytes();
    Place {
        chat: Some(ANA),
        key: vec![12, high, low, number],
    }
}

/// 300 pictures with 16 pieces each, with small pieces to stay fast.
fn pictures() -> Changes {
    let mut changes = Changes::default();
    changes
        .records
        .insert(place(Some(ANA), 3), Some(b"contact".to_vec()));
    for picture in 0..PICTURES {
        for number in 0..16 {
            let value = [picture.to_be_bytes().as_slice(), &[number]].concat();
            changes.records.insert(piece(picture, number), Some(value));
        }
    }
    changes
}

#[test]
fn opening_returns_the_places_of_pieces_but_not_their_bytes() {
    let hardware = Hardware::new(1, usize::MAX);
    let (mut disk, _) = open(&hardware).unwrap();
    disk.save(&pictures()).unwrap();
    drop(disk);
    let (mut disk, found) = open(&hardware).unwrap();
    let pieces: Vec<_> = found.iter().filter(|(place, _)| place.is_piece()).collect();
    assert_eq!(pieces.len(), 300 * 16);
    assert!(
        pieces.iter().all(|(_, value)| value.is_empty()),
        "ADR-0054: piece bytes in memory"
    );
    assert_eq!(
        found[&place(Some(ANA), 3)],
        b"contact",
        "other records keep their values"
    );
    assert_eq!(disk.read(&piece(299, 15)), Ok(Some(vec![1, 43, 15])));
    assert_eq!(disk.read(&piece(0, 0)), Ok(Some(vec![0, 0, 0])));
    assert_eq!(
        disk.read(&place(Some(ANA), 9)),
        Ok(None),
        "nothing is there"
    );
}

/// The key of a forgotten chat is gone before its rows, so a late read finds nothing (ADR-0021).
#[test]
fn a_piece_of_a_forgotten_chat_cannot_be_read() {
    let hardware = Hardware::new(1, usize::MAX);
    let (mut disk, _) = open(&hardware).unwrap();
    disk.save(&pictures()).unwrap();
    disk.save(&forget(ANA)).unwrap();
    assert_eq!(disk.read(&piece(0, 0)), Ok(None));
}
