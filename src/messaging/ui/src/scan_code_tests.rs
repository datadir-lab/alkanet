// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A scanner reads the picture of our code back. See ADR-0031.

use super::{LIGHT, MODULE, QUIET, picture};
use alkanet_messaging_core::SCAN_MARKER;

const CODE: &str = "05179 33820 61447 90215 38862 14093";

fn read(side: u32, rgba: &[u8], step: usize) -> String {
    let side = usize::try_from(side).expect("small") / step;
    let mut image = rqrr::PreparedImage::prepare_from_greyscale(side, side, |x, y| {
        rgba[(y * step * side * step + x * step) * 4]
    });
    let grids = image.detect_grids();
    assert_eq!(grids.len(), 1, "one code in the picture");
    let (meta, text) = grids[0].decode().expect("a scanner reads it");
    assert_eq!(
        meta.ecc_level, 3,
        "correction level Q, as the format bits number it"
    );
    text
}

#[test]
fn a_scanner_reads_back_only_the_marker_and_the_digits() {
    let (side, rgba) = picture(CODE).expect("it can be made");
    let digits: String = CODE.chars().filter(char::is_ascii_digit).collect();
    let expected = format!("{SCAN_MARKER}{digits}");
    assert_eq!(read(side, &rgba, 1), expected);
    // As large as on a screen with a scale of 1.
    assert_eq!(read(side, &rgba, 2), expected);
}

#[test]
fn the_code_has_a_quiet_zone_of_four_modules() {
    let (side, rgba) = picture(CODE).expect("it can be made");
    let side = usize::try_from(side).expect("small");
    let edge = QUIET * MODULE;
    for y in 0..side {
        for x in 0..side {
            if x < edge || y < edge || x >= side - edge || y >= side - edge {
                let at = (y * side + x) * 4;
                assert_eq!(rgba[at..at + 4], LIGHT, "at {x}, {y}");
            }
        }
    }
    assert!(
        rgba.chunks(4).any(|pixel| pixel != LIGHT),
        "something is drawn"
    );
}
