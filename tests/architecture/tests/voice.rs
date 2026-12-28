// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0042.

use architecture_tests::boundary::missing_tests;
use architecture_tests::source::files;

/// The only file that may turn the microphone on.
const SOUND: &str = "src/apps/desktop/src/sound.rs";

#[test]
fn only_one_place_uses_the_microphone() {
    for (path, source) in files("src", ".rs") {
        let listens = ["AudioInputStream", "Recorder", "FakeMicrophone", "Camera"]
            .iter()
            .any(|name| source.contains(name));
        assert!(
            !listens || path == SOUND || path.contains("/tests/"),
            "ADR-0042: {path} must use `Take` in {SOUND}"
        );
    }
}

#[test]
fn attacks_with_recordings_are_tested() {
    let sources = [
        files("src/voice", ".rs"),
        files("src/messaging/core/tests", ".rs"),
        files("src/apps/desktop/tests/chat", ".rs"),
    ];
    let required = [
        "the_size_depends_only_on_the_length",
        "every_content_can_be_played",
        "wrong_lengths_are_refused",
        "a_recording_cannot_become_a_picture",
        "the_microphone_is_never_on_for_a_chat_that_nobody_sees",
        "a_recording_of_a_deleted_chat_is_gone",
    ];
    let missing = missing_tests(&sources.concat(), &required);
    assert!(missing.is_empty(), "ADR-0042: {missing:?} are missing");
}
