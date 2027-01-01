// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Our picture for contacts, and theirs for us. See ADR-0062.

use crate::photo::{SECRET, encode, holds, photo};
use crate::{ask, helper};
use alkanet_pictures_core::{Answer, Job, PORTRAIT_BYTES, PORTRAIT_SIDE, Trouble, is_portrait};

#[test]
fn nothing_hidden_in_a_profile_picture_is_sent() {
    let photo = photo(400, 200);
    assert!(holds(&photo, SECRET));
    let cleaned = helper()
        .portrait(photo, PORTRAIT_BYTES)
        .expect("it is a photo");
    assert!(!holds(&cleaned, SECRET));
    assert!(!holds(&cleaned, b"Exif"));
    assert!(!holds(&cleaned[1..], &[0xff, 0xd8]), "a preview is left");
    assert!(is_portrait(&cleaned), "a contact accepts it");
    let shown = helper()
        .show(cleaned, PORTRAIT_SIDE)
        .expect("we can show it");
    assert_eq!(
        (shown.width(), shown.height()),
        (200, 200),
        "a square from the middle"
    );
}

#[test]
fn a_large_photo_becomes_a_small_square() {
    let noise = |x: u32, y: u32| {
        let mixed =
            (x.wrapping_mul(0x9e37_79b1) ^ y.wrapping_mul(0x85eb_ca77)).wrapping_mul(0xc2b2_ae3d);
        let [_, red, green, blue] = mixed.to_be_bytes();
        [red, green, blue]
    };
    let job = Job::Portrait {
        most: PORTRAIT_BYTES,
    };
    let Ok(Answer::Cleaned(cleaned)) = crate::ask(job, &encode(2000, 1500, noise)) else {
        panic!("it is a photo");
    };
    assert!(
        cleaned.len() <= PORTRAIT_BYTES as usize,
        "{}",
        cleaned.len()
    );
    assert!(is_portrait(&cleaned));
    let Ok(Answer::Shown(shown)) = ask(
        Job::Show {
            longest: PORTRAIT_SIDE,
        },
        &cleaned,
    ) else {
        panic!("we can show it");
    };
    assert_eq!(shown.width(), shown.height());
    assert!(shown.width() <= PORTRAIT_SIDE);
}

#[test]
fn a_dishonest_answer_for_a_profile_picture_is_refused() {
    let job = Job::Portrait {
        most: PORTRAIT_BYTES,
    };
    let large = encode(600, 600, |x, y| [x.to_be_bytes()[3], y.to_be_bytes()[3], 0]);
    let answer = Answer::Cleaned(large).to_bytes();
    assert_eq!(job.check(&answer), Err(Trouble::Broken), "too large a side");
}
