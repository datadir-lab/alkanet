// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Decodes pictures. Runs as a program of its own, which never sees keys or chats. See ADR-0041.

use alkanet_pictures_core::{Answer, Job, PORTRAIT_BYTES, PORTRAIT_SIDE, Pixels, Trouble, turn_of};
use alkanet_pictures_helper::Kind;
use rune_codecs::{AlphaMode, CodecError, png};
use rune_jpeg::JpegError;
use std::io::{Read, Write};

/// How the app starts itself for this.
pub const ARGUMENT: &str = "--decode-a-picture";

/// The longer side of a picture that we send.
const LONGEST: u32 = 1600;
/// Smaller and coarser, until it fits.
const TRIES: [(u32, u8); 5] = [
    (LONGEST, 85),
    (LONGEST, 70),
    (1280, 70),
    (1024, 60),
    (640, 50),
];
/// Our picture for contacts: smaller and coarser, until it fits (ADR-0062).
const PORTRAIT_TRIES: [(u32, u8); 6] = [
    (PORTRAIT_SIDE, 85),
    (PORTRAIT_SIDE, 70),
    (PORTRAIT_SIDE, 55),
    (PORTRAIT_SIDE, 40),
    (384, 40),
    (256, 35),
];
/// The most pixels of a file that we choose ourselves. Large phone cameras make 50 million.
const OWN_PIXELS: u64 = 64_000_000;
const OWN_SIDE: u32 = 16_384;
const OWN_MEMORY: usize = 400_000_000;
/// Pictures from chats are only as large as our own app makes them.
const THEIR_MEMORY: usize = 32_000_000;

/// Reads one question, and writes one answer.
///
/// # Errors
/// If the app does not listen any more.
pub fn run(input: impl Read, output: impl Write) -> std::io::Result<()> {
    reply(input, output, |_| true)
}

/// The same, but only a job of the kind that the program was locked in for (ADR-0055).
///
/// # Errors
/// If the app does not listen any more.
pub fn run_only(kind: Kind, input: impl Read, output: impl Write) -> std::io::Result<()> {
    reply(input, output, |job| kind.allows(job))
}

fn reply(
    mut input: impl Read,
    mut output: impl Write,
    allowed: impl Fn(Job) -> bool,
) -> std::io::Result<()> {
    let mut question = Vec::new();
    input.read_to_end(&mut question)?;
    output.write_all(&answer(&question, allowed).to_bytes())?;
    output.flush()
}

fn answer(question: &[u8], allowed: impl Fn(Job) -> bool) -> Answer {
    let done = match Job::read(question) {
        Some((job, _)) if !allowed(job) => Err(Trouble::Unknown),
        Some((Job::Clean { most }, file)) => clean(file, most).map(Answer::Cleaned),
        Some((Job::Show { longest }, picture)) => show(picture, longest).map(Answer::Shown),
        Some((Job::Portrait { most }, file)) => portrait(file, most).map(Answer::Cleaned),
        None => Err(Trouble::Unknown),
    };
    done.unwrap_or_else(Answer::Refused)
}

/// Only the visible pixels go into the new file, so the place, the camera and small previews are gone.
fn clean(file: &[u8], most: u32) -> Result<Vec<u8>, Trouble> {
    shrink_until_fits(open(file)?, &TRIES, most)
}

/// The same, as a square from the middle.
fn portrait(file: &[u8], most: u32) -> Result<Vec<u8>, Trouble> {
    let square = middle_square(&open(file)?)?;
    shrink_until_fits(square, &PORTRAIT_TRIES, most.min(PORTRAIT_BYTES))
}

fn middle_square(pixels: &Pixels) -> Result<Pixels, Trouble> {
    let width = usize::try_from(pixels.width()).map_err(|_| Trouble::TooLarge)?;
    let height = usize::try_from(pixels.height()).map_err(|_| Trouble::TooLarge)?;
    let side = width.min(height);
    let (left, top) = ((width - side) / 2, (height - side) / 2);
    let rows = pixels.rgb().chunks_exact(width * 3).skip(top).take(side);
    let rgb = rows.flat_map(|row| &row[left * 3..(left + side) * 3]);
    let side = u32::try_from(side).map_err(|_| Trouble::TooLarge)?;
    Pixels::new(side, side, rgb.copied().collect()).ok_or(Trouble::Broken)
}

fn shrink_until_fits(
    mut pixels: Pixels,
    tries: &[(u32, u8)],
    most: u32,
) -> Result<Vec<u8>, Trouble> {
    for &(longest, quality) in tries {
        pixels = pixels.shrink(longest);
        let (width, height) = (pixels.width(), pixels.height());
        let encoded = rune::encode_jpeg_rgb8(width, height, pixels.rgb(), quality);
        let encoded = encoded.map_err(|_| Trouble::Broken)?;
        if u32::try_from(encoded.len()).is_ok_and(|size| size <= most) {
            return Ok(encoded);
        }
    }
    Err(Trouble::TooLarge)
}

/// A photo or a drawing of our own, upright.
fn open(file: &[u8]) -> Result<Pixels, Trouble> {
    let (pixels, exif) = if file.starts_with(&png::PNG_SIGNATURE) {
        let limits = rune_codecs::DecodeLimits::new(OWN_SIDE, OWN_SIDE, OWN_PIXELS, OWN_MEMORY);
        let decoded = png::decode_with_alpha(file, limits, AlphaMode::Premultiplied);
        let decoded = decoded.map_err(|error| trouble_with_png(&error))?;
        let (width, height) = (decoded.info.width, decoded.info.height);
        let rgb = on_white(&decoded.pixels);
        (Pixels::new(width, height, rgb), decoded.info.exif)
    } else if file.starts_with(&[0xff, 0xd8]) {
        let limits = rune_jpeg::DecodeLimits::new(OWN_SIDE, OWN_SIDE, OWN_PIXELS, OWN_MEMORY);
        let decoded = rune_jpeg::decode_rgb8(file, limits);
        let decoded = decoded.map_err(|error| trouble_with_jpeg(&error))?;
        let (width, height) = (decoded.info.width, decoded.info.height);
        let pixels = Pixels::new(width, height, decoded.pixels);
        (pixels, decoded.info.exif)
    } else {
        return Err(Trouble::Unknown);
    };
    let pixels = pixels.ok_or(Trouble::Broken)?.shrink(LONGEST);
    Ok(pixels.turn(turn_of(&exif.unwrap_or_default())))
}

/// Only the kind of file that [`clean`] makes. Everything else is refused before it is decoded.
fn show(picture: &[u8], longest: u32) -> Result<Pixels, Trouble> {
    let pixels = u64::from(LONGEST) * u64::from(LONGEST);
    let limits = rune_jpeg::DecodeLimits::new(LONGEST, LONGEST, pixels, THEIR_MEMORY);
    let decoded = rune_jpeg::decode_rgb8(picture, limits.with_max_scans(1));
    let decoded = decoded.map_err(|error| trouble_with_jpeg(&error))?;
    let pixels = Pixels::new(decoded.info.width, decoded.info.height, decoded.pixels);
    Ok(pixels.ok_or(Trouble::Broken)?.shrink(longest))
}

/// Puts a white sheet behind colours that were multiplied with their opacity.
fn on_white(rgba: &[u8]) -> Vec<u8> {
    let pixels = rgba.as_chunks::<4>().0.iter();
    let opaque = |[red, green, blue, opacity]: &[u8; 4]| {
        [red, green, blue].map(|colour| colour.saturating_add(255 - opacity))
    };
    pixels.flat_map(opaque).collect()
}

const fn trouble_with_png(error: &CodecError) -> Trouble {
    match error {
        CodecError::DimensionsExceeded { .. }
        | CodecError::PixelsExceeded { .. }
        | CodecError::MemoryLimitExceeded { .. } => Trouble::TooLarge,
        _ => Trouble::Broken,
    }
}

const fn trouble_with_jpeg(error: &JpegError) -> Trouble {
    match error {
        JpegError::DimensionsExceeded { .. }
        | JpegError::PixelsExceeded { .. }
        | JpegError::MemoryLimitExceeded { .. } => Trouble::TooLarge,
        _ => Trouble::Broken,
    }
}
