// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Why a file did not become our picture. See ADR-0062.

use crate::language_tests::screen_for;
use crate::pretended::Pretended;
use crate::scenes::me_with;
use alkanet_messaging_ui::{FaceChoice, Screen, tr};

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

#[test]
fn a_picture_that_could_not_be_saved_says_so() {
    let runtime = screen_for(not_saved, (920.0, 2000.0));
    assert!(runtime.find("face-trouble").is_some());
    let texts = runtime
        .elements()
        .into_iter()
        .filter_map(|element| element.text);
    let expected = tr!("face.not-saved");
    assert!(
        texts.into_iter().any(|text| text == expected),
        "`{expected}` is not shown"
    );
}

#[test]
fn nothing_is_said_while_a_picture_is_cleaned() {
    let runtime = screen_for(cleaning, (920.0, 2000.0));
    assert!(runtime.find("face-trouble").is_none());
}
