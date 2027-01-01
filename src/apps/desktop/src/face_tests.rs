// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Why a file did not become our picture. See ADR-0062.

use crate::language_tests::screen_for;
use crate::pretended::Pretended;
use crate::scenes::me_with;
use alkanet_messaging_ui::words::{KEYS, Key, WORDS};
use alkanet_messaging_ui::{FaceChoice, Screen};

fn not_saved(screen: &mut Screen) {
    me_with(screen, || Pretended {
        face_choice: Some(FaceChoice::NotSaved),
        ..Pretended::default()
    });
}

fn cleaning(screen: &mut Screen) {
    me_with(screen, || Pretended {
        face_choice: Some(FaceChoice::Cleaning),
        ..Pretended::default()
    });
}

/// Other tests change the language of the whole program, so any language counts.
#[test]
fn a_picture_that_could_not_be_saved_says_so() {
    let runtime = screen_for(not_saved, (920.0, 2000.0));
    assert!(runtime.find("face-trouble").is_some());
    let key = Key::named(KEYS, "face.not-saved");
    let expected: Vec<_> = (0..WORDS.locales().len())
        .map(|locale| WORDS.text_in(locale, key))
        .collect();
    let mut texts = runtime
        .elements()
        .into_iter()
        .filter_map(|element| element.text);
    assert!(
        texts.any(|text| expected.contains(&text.as_str())),
        "none of {expected:?} is shown"
    );
}

#[test]
fn nothing_is_said_while_a_picture_is_cleaned() {
    let runtime = screen_for(cleaning, (920.0, 2000.0));
    assert!(runtime.find("face-trouble").is_none());
}
