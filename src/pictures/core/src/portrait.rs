// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Pictures of people. Apps show them without a tap, so they are checked before anything decodes them. See
//! ADR-0056.

/// The longest side of a picture of a person, in pixels.
pub const PORTRAIT_SIDE: u32 = 512;

/// The most bytes of a picture of a person.
pub const PORTRAIT_BYTES: u32 = 60_000;

/// Whether this is what the program that cleans pictures makes for a person: a JPEG with one frame of the
/// simplest kind, one scan, and at most [`PORTRAIT_SIDE`] pixels on each side. It reads only the markers.
#[must_use]
pub fn is_portrait(file: &[u8]) -> bool {
    let fits = u32::try_from(file.len()).is_ok_and(|size| size <= PORTRAIT_BYTES);
    fits && file.strip_prefix(&[0xff, 0xd8]).is_some_and(markers_fit)
}

/// What was found so far.
#[derive(Default)]
struct Found {
    frame: bool,
    scans: u8,
}

fn markers_fit(mut rest: &[u8]) -> bool {
    let mut found = Found::default();
    loop {
        let [0xff, marker, tail @ ..] = rest else {
            return false;
        };
        let next = match *marker {
            // The end. Nothing may follow it.
            0xd9 => return found.frame && found.scans == 1 && tail.is_empty(),
            0xc0 | 0xc1 => frame(tail, &mut found),
            0xda => scan(tail, &mut found),
            // Huffman and quantisation tables, restart intervals, comments and application data.
            0xc4 | 0xdb | 0xdd | 0xe0..=0xef | 0xfe => segment(tail).map(|(_, rest)| rest),
            // Progressive, lossless and arithmetic frames, and everything unknown.
            _ => None,
        };
        let Some(next) = next else {
            return false;
        };
        rest = next;
    }
}

/// The content of a segment, and what follows it.
fn segment(tail: &[u8]) -> Option<(&[u8], &[u8])> {
    let (length, _) = tail.split_first_chunk::<2>()?;
    let length = usize::from(u16::from_be_bytes(*length));
    let (segment, rest) = tail.split_at_checked(length.checked_sub(2)? + 2)?;
    Some((&segment[2..], rest))
}

fn frame<'a>(tail: &'a [u8], found: &mut Found) -> Option<&'a [u8]> {
    let (content, rest) = segment(tail)?;
    let [8, height_1, height_2, width_1, width_2, ..] = *content else {
        return None;
    };
    let sides = [[height_1, height_2], [width_1, width_2]].map(u16::from_be_bytes);
    let sides_fit = sides
        .iter()
        .all(|side| (1..=PORTRAIT_SIDE).contains(&u32::from(*side)));
    if found.frame || !sides_fit {
        return None;
    }
    found.frame = true;
    Some(rest)
}

/// Skips the scan and its coded data, up to the next marker.
fn scan<'a>(tail: &'a [u8], found: &mut Found) -> Option<&'a [u8]> {
    let (_, data) = segment(tail)?;
    found.scans += 1;
    if !found.frame || found.scans > 1 {
        return None;
    }
    let is_marker = |pair: &[u8]| pair[0] == 0xff && !matches!(pair[1], 0 | 0xd0..=0xd7);
    let end = data.windows(2).position(is_marker)?;
    Some(&data[end..])
}

#[cfg(test)]
mod tests {
    use super::is_portrait;
    use alloc::vec::Vec;

    fn jpeg(height: u16, width: u16, scans: usize) -> Vec<u8> {
        let ([h1, h2], [w1, w2]) = (height.to_be_bytes(), width.to_be_bytes());
        let table = [0xff, 0xdb, 0, 3, 0];
        let frame = [0xff, 0xc0, 0, 11, 8, h1, h2, w1, w2, 1, 1, 0x11, 0];
        let scan = [
            0xff, 0xda, 0, 8, 1, 1, 0, 0, 0x3f, 0, 0xff, 0, 0xff, 0xd0, 7,
        ];
        let scans = scan.repeat(scans);
        [&[0xff, 0xd8][..], &table, &frame, &scans, &[0xff, 0xd9]].concat()
    }

    #[test]
    fn only_what_our_app_makes_is_a_portrait() {
        assert!(is_portrait(&jpeg(512, 512, 1)));
        assert!(is_portrait(&jpeg(1, 300, 1)));
        let mut progressive = jpeg(64, 64, 1);
        progressive[8] = 0xc2;
        let mut trailing = jpeg(64, 64, 1);
        trailing.push(0);
        let refused = [
            jpeg(513, 64, 1),
            jpeg(64, 513, 1),
            jpeg(0, 64, 1),
            jpeg(64, 64, 2),
            jpeg(64, 64, 0),
            progressive,
            trailing,
            jpeg(64, 64, 1)[..20].to_vec(),
            [0xff, 0xd8, 0xff, 0xd9].to_vec(),
            Vec::new(),
        ];
        for file in refused {
            assert!(!is_portrait(&file), "{file:02x?}");
        }
    }
}
