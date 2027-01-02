// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The pictures of a move to another relay show each step (ADR-0073).

use crate::language_tests::screen_for;
use crate::pretended_relaying::SCENES;

const SMALLEST: (f32, f32) = (640.0, 420.0);

fn shows(name: &str, key: &str) -> bool {
    let scene = SCENES.iter().find(|(scene, _)| *scene == name);
    let (_, scene) = scene.expect("the scene exists");
    screen_for(*scene, (920.0, 2000.0)).find(key).is_some()
}

#[test]
fn the_relay_page_shows_each_step_of_a_move() {
    assert!(
        shows("relay", "change-relay"),
        "ADR-0073: the relay can be changed"
    );
    assert!(!shows("relay", "moving"), "no move, no progress");
    assert!(shows("relay-moving", "moving"), "ADR-0073: who has moved");
    assert!(
        shows("relay-moving", "replace-public-relay"),
        "the public address stays"
    );
    assert!(
        shows("relay-tor", "use-tor"),
        "ADR-0073: Tor is offered, not switched on"
    );
    assert!(!shows("relay", "use-tor"));
    assert!(
        shows("relay-confirm", "move-relay"),
        "nothing moves before a confirmation"
    );
}

#[test]
fn a_relay_that_tor_cannot_reach_is_named_in_the_form() {
    let scene = SCENES.iter().find(|(scene, _)| *scene == "relay-form");
    let (_, scene) = scene.expect("the scene exists");
    let place = screen_for(*scene, SMALLEST).find("relay-reach");
    assert!(place.is_some(), "ADR-0035: the form warns before the move");
}
