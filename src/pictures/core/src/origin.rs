// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What a camera wrote into a photo. Only how it was held is used, and nothing is passed on.

use crate::pixels::Turn;

/// Reads how the camera was held from the `Exif` data of a photo, without its first six bytes.
#[must_use]
pub fn turn_of(exif: &[u8]) -> Turn {
    number(exif).map_or(Turn::None, Turn::from_number)
}

const ORIENTATION: u16 = 0x0112;
const SHORT: u16 = 3;

fn number(exif: &[u8]) -> Option<u16> {
    let is_little = match exif.get(..4)? {
        b"II*\0" => true,
        b"MM\0*" => false,
        _ => return None,
    };
    let short = |at: usize| {
        let bytes = exif.get(at..at.checked_add(2)?)?.try_into().ok()?;
        Some(if is_little {
            u16::from_le_bytes(bytes)
        } else {
            u16::from_be_bytes(bytes)
        })
    };
    let start: [u8; 4] = exif.get(4..8)?.try_into().ok()?;
    let start = if is_little {
        u32::from_le_bytes(start)
    } else {
        u32::from_be_bytes(start)
    };
    let start = usize::try_from(start).ok()?;
    let entries = usize::from(short(start)?);
    let mut places = (0..entries).map_while(|entry| start.checked_add(2 + entry * 12));
    let found = places.find(|at| short(*at) == Some(ORIENTATION))?;
    (short(found + 2)? == SHORT).then(|| short(found + 8))?
}

#[cfg(test)]
mod tests {
    use super::turn_of;
    use crate::pixels::Turn;

    const LITTLE: &[u8] = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0";
    const BIG: &[u8] = b"MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x08\0\0";

    #[test]
    fn both_byte_orders_are_read() {
        assert_eq!(turn_of(LITTLE), Turn::Right);
        assert_eq!(turn_of(BIG), Turn::Left);
    }

    #[test]
    fn broken_data_turns_nothing() {
        for end in 0..LITTLE.len() - 3 {
            assert_eq!(turn_of(&LITTLE[..end]), Turn::None, "{end}");
        }
        assert_eq!(turn_of(b"II*\0\xff\xff\xff\xff"), Turn::None);
        assert_eq!(turn_of(b"MM\0*\xff\xff\xff\xff\xff"), Turn::None);
    }
}
