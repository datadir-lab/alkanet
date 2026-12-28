// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0041.

use architecture_tests::boundary::missing_tests;
use architecture_tests::source::{files, read};

/// The only file that may decode a picture.
const DECODING: &str = "src/apps/desktop/src/decoding.rs";

#[test]
fn dangerous_pictures_stay_outside() {
    for (path, source) in files("src", ".rs") {
        let decodes = ["rune_jpeg", "rune_codecs", "ImageCache", "rune_webp"]
            .iter()
            .any(|decoder| source.contains(decoder));
        let is_test = path.contains("/tests/");
        assert!(
            !decodes || is_test || path == DECODING,
            "ADR-0041: {path} must ask `alkanet-pictures-helper` instead of decoding"
        );
        assert!(
            !source.contains("decoding::run") || is_test || path == "src/apps/desktop/src/main.rs",
            "ADR-0041: {path} would decode next to the keys"
        );
    }
    let manifest = read("Cargo.toml");
    let (_, rune) = manifest
        .split_once("[workspace.dependencies.rune]")
        .expect("ADR-0018 requires a section for Rune");
    let rune = rune.split("\n[").next().unwrap_or_default();
    for kind in [
        "jpeg", "png", "webp", "gif", "svg", "bmp", "ico", "avif", "heif", "jxl",
    ] {
        assert!(
            !rune.contains(&format!("\"{kind}\"")),
            "ADR-0041: with `{kind}`, Rune decodes pictures inside the app"
        );
    }
}

#[test]
fn attacks_with_pictures_are_tested() {
    let sources = [
        files("src/pictures", ".rs"),
        files("src/apps/desktop/tests/pictures", ".rs"),
    ];
    let required = [
        "nothing_hidden_in_a_photo_is_sent",
        "only_pictures_like_ours_are_decoded",
        "a_picture_that_claims_to_be_huge_is_refused",
        "damaged_pictures_do_not_stop_the_program",
        "a_program_that_never_answers_is_stopped",
        "a_program_cannot_fill_our_memory",
        "a_program_that_crashes_gives_no_picture",
        "the_program_learns_nothing_from_the_surroundings",
        "a_dishonest_answer_is_refused",
    ];
    let missing = missing_tests(&sources.concat(), &required);
    assert!(missing.is_empty(), "ADR-0041: {missing:?} are missing");
}
