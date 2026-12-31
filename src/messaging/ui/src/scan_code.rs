// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Our code as a picture that the other person scans when both are together. See ADR-0031 and
//! `docs/protocol/scan-code.md`.
//!
//! It holds the same digits as the text below it, so it is as strong and as linkable as they are.

use crate::parts::note;
use crate::screen::Screen;
use crate::tr;
use alkanet_messaging_core::scan_text;
use qrcode::{Color, EcLevel, QrCode};
use rune::tok::Theme;
use rune::{El, Pixels, SurfaceFit, col};

/// Empty modules around the code, as the QR standard asks, so that scanners find its edge.
const QUIET: usize = 4;
/// Pixels of one module in the picture. Twice as many as on the screen, so it stays sharp on screens with a scale of 2.
const MODULE: usize = 14;
/// Dark on light in every theme, because many scanners read nothing else.
const DARK: [u8; 4] = [0, 0, 0, 255];
const LIGHT: [u8; 4] = [255, 255, 255, 255];

/// The picture of a code: its side in pixels and its RGBA rows. Correction level Q, so that a quarter of it can be
/// unreadable, at the same size as level M for this much text.
#[must_use]
pub fn picture(code: &str) -> Option<(u32, Vec<u8>)> {
    let qr = QrCode::with_error_correction_level(scan_text(code), EcLevel::Q).ok()?;
    let (width, colors) = (qr.width(), qr.to_colors());
    let side = (width + 2 * QUIET) * MODULE;
    let mut rgba = Vec::with_capacity(side * side * 4);
    for y in 0..side {
        let row = (y / MODULE).wrapping_sub(QUIET);
        for x in 0..side {
            let column = (x / MODULE).wrapping_sub(QUIET);
            let dark = row < width && column < width && colors[row * width + column] == Color::Dark;
            rgba.extend_from_slice(if dark { &DARK } else { &LIGHT });
        }
    }
    Some((u32::try_from(side).ok()?, rgba))
}

impl Screen {
    /// Keeps our code, and makes its picture once for the screen instead of in every frame.
    pub fn set_own_code(&mut self, code: String) {
        let picture = picture(&code).map(|(side, rgba)| Pixels::from_rgba(side, side, rgba));
        self.own_scan = picture.unwrap_or_default();
        self.own_code = code;
    }
}

/// The picture, with a line that says what it is for. Nothing if it could not be made.
pub fn scan_code(screen: &Screen, name: &str, theme: &Theme) -> Option<El> {
    let (side, _) = screen.own_scan.size();
    let side = f32::from(u16::try_from(side).ok().filter(|side| *side > 0)?) / 2.0;
    let shown = col()
        .key("scan-code")
        .role("image")
        .label(tr!("check.scan.label"))
        .w(side)
        .h(side)
        .pixels_fit(&screen.own_scan, SurfaceFit::Fit);
    let words = note(tr!("check.scan.text", name = name), theme);
    Some(col().gap(8.0).child(shown).child(words))
}

#[cfg(test)]
mod tests {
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
}
