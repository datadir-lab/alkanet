// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What a person has to know or do is on the screen, also in the smallest window. See ADR-0039.

use crate::language_tests::screen_for;
use crate::scenes::SCENES;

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
