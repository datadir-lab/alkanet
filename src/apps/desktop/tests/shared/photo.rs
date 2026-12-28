// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Photos for tests, with everything that cameras hide in them.

pub const SECRET: &[u8] = b"48.7164 N, 21.2611 E";

pub fn encode(width: u32, height: u32, colour: impl Fn(u32, u32) -> [u8; 3]) -> Vec<u8> {
    let places = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
    let rgb: Vec<u8> = places.flat_map(|(x, y)| colour(x, y)).collect();
    rune::encode_jpeg_rgb8(width, height, &rgb, 90).expect("these pixels are a picture")
}

/// Dark above, bright below.
pub fn plain(width: u32, height: u32) -> Vec<u8> {
    encode(width, height, |_, y| {
        [if y < height / 2 { 20 } else { 230 }; 3]
    })
}

/// A photo as cameras write it: with the place, a small preview, and turned to the right.
pub fn photo(width: u32, height: u32) -> Vec<u8> {
    let mut hidden = b"Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0".to_vec();
    hidden.extend_from_slice(SECRET);
    hidden.extend(plain(16, 8));
    let length = u16::try_from(hidden.len() + 2).expect("it is short");
    let (start, rest) = (&[0xff, 0xd8], &plain(width, height)[2..]);
    [
        start,
        &[0xff, 0xe1][..],
        &length.to_be_bytes(),
        &hidden,
        rest,
    ]
    .concat()
}

pub fn holds(bytes: &[u8], part: &[u8]) -> bool {
    bytes.windows(part.len()).any(|window| window == part)
}
