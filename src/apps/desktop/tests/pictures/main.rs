// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Pictures that tell too much, and pictures that are made to do damage. See ADR-0041.

mod locked;
#[path = "../shared/photo.rs"]
mod photo;
mod portrait;

use alkanet_desktop::decoding;
use alkanet_pictures_core::{Answer, Job, Pixels, Trouble};
use alkanet_pictures_helper::Helper;
use photo::{SECRET, encode, holds, photo, plain};
use std::time::Duration;

const MOST: u32 = 960_000;

/// The real program, as the app starts it.
fn helper() -> Helper {
    let program = env!("CARGO_BIN_EXE_alkanet").into();
    let patience = Duration::from_secs(60);
    Helper::new(program, [decoding::ARGUMENT.into()], patience)
}

/// The same without starting a program, for many pictures.
fn ask(job: Job, picture: &[u8]) -> Result<Answer, Trouble> {
    let question = [&job.to_bytes()[..], picture].concat();
    let mut answer = Vec::new();
    decoding::run(&question[..], &mut answer).expect("memory can be written");
    job.check(&answer)
}

#[test]
fn nothing_hidden_in_a_photo_is_sent() {
    let photo = photo(400, 200);
    assert!(holds(&photo, SECRET));
    let cleaned = helper().clean(photo, MOST).expect("it is a photo");
    assert!(!holds(&cleaned, SECRET));
    assert!(!holds(&cleaned, b"Exif"));
    assert!(!holds(&cleaned[1..], &[0xff, 0xd8]), "a preview is left");
    let shown = helper()
        .show(cleaned, 1600)
        .expect("we can show what we send");
    assert_eq!((shown.width(), shown.height()), (200, 400), "it is upright");
}

#[test]
fn a_large_photo_becomes_small_enough() {
    let noise = |x: u32, y: u32| {
        let mixed =
            (x.wrapping_mul(0x9e37_79b1) ^ y.wrapping_mul(0x85eb_ca77)).wrapping_mul(0xc2b2_ae3d);
        let [_, red, green, blue] = mixed.to_be_bytes();
        [red, green, blue]
    };
    let cleaned = helper()
        .clean(encode(2000, 1500, noise), MOST)
        .expect("it is a photo");
    assert!(cleaned.len() <= MOST as usize, "{}", cleaned.len());
    let shown = helper()
        .show(cleaned, 320)
        .expect("we can show what we send");
    assert_eq!((shown.width(), shown.height()), (320, 240));
}

#[test]
fn only_pictures_like_ours_are_decoded() {
    let show = |picture: &[u8]| ask(Job::Show { longest: 320 }, picture);
    assert!(show(&plain(1600, 8)).is_ok());
    assert_eq!(show(&plain(1608, 8)), Err(Trouble::TooLarge));
    let drawing = rune_codecs::png::encode_rgb8(1, 1, &[1, 2, 3]).expect("one pixel");
    assert!(ask(Job::Clean { most: MOST }, &drawing).is_ok());
    assert!(show(&drawing).is_err());
    assert!(show(b"").is_err());
    assert!(show(b"<svg><script>alert(1)</script></svg>").is_err());
}

#[test]
fn a_picture_that_claims_to_be_huge_is_refused() {
    let mut picture = plain(16, 16);
    let frame = picture.windows(2).position(|two| two == [0xff, 0xc0]);
    let size = frame.expect("the encoder writes a frame") + 5;
    picture[size..size + 4].fill(0xff);
    for job in [Job::Show { longest: 320 }, Job::Clean { most: MOST }] {
        assert_eq!(ask(job, &picture), Err(Trouble::TooLarge));
    }
}

#[test]
fn damaged_pictures_do_not_stop_the_program() {
    let whole = photo(64, 32);
    for round in 0..600_usize {
        let mut picture = whole.clone();
        picture[round * 7919 % whole.len()] = u8::try_from(round % 256).expect("it is a byte");
        picture[round * 104_729 % whole.len()] ^= 0x55;
        picture.truncate(whole.len() - round % 50);
        // Any answer is fine, but there has to be one.
        let _ = ask(Job::Show { longest: 320 }, &picture);
        let _ = ask(Job::Clean { most: MOST }, &picture);
    }
}

#[test]
fn clear_parts_of_a_drawing_become_white() {
    let clear = rune_codecs::png::encode_rgba8(8, 8, &[0; 256]).expect("64 pixels");
    let cleaned = helper().clean(clear, MOST).expect("it is a drawing");
    let white = Pixels::new(8, 8, vec![255; 192]).expect("the size fits");
    assert_eq!(helper().show(cleaned, 8), Ok(white));
}
