// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What a person has to know or do is on the screen, also in the smallest window. See ADR-0039.

use crate::language_tests::screen_for;
use crate::scenes::SCENES;
use alkanet_messaging_ui::tr;

const SMALLEST: (f32, f32) = (640.0, 420.0);

#[test]
fn warnings_are_visible_without_pressing_anything() {
    let expected = [
        // They want us to meet someone, and Tor does not run.
        ("chat", "suggestion-0"),
        ("chat", "waiting"),
        ("blocked", "standing"),
        ("unconfirmed", "waiting"),
        ("request", "doubt"),
        ("introduced", "checked"),
        ("different", "different"),
    ];
    for (name, key) in expected {
        let scene = SCENES.iter().find(|(scene, _)| *scene == name);
        let (_, scene) = scene.expect("the scene exists");
        let place = screen_for(*scene, SMALLEST).find(key);
        let is_visible = place
            .is_some_and(|(x, y)| (0.0..SMALLEST.0).contains(&x) && (0.0..SMALLEST.1).contains(&y));
        assert!(is_visible, "`{name}` hides `{key}`: {place:?}");
    }
}

#[test]
fn a_public_address_too_large_for_a_relay_is_warned_about() {
    let (_, scene) = crate::public_scenes::SCENES[0];
    let screen = screen_for(scene, SMALLEST);
    let place = screen.find("public-state");
    let is_visible = place.is_some_and(|(x, y)| x < SMALLEST.0 && y < SMALLEST.1);
    assert!(is_visible, "the state is hidden: {place:?}");
    let said = tr!("public.too-large");
    let mut texts = screen.elements().into_iter().filter_map(|one| one.text);
    assert!(texts.any(|text| text == said), "it says why");
}
