// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0034, ADR-0035 and ADR-0039.

use architecture_tests::boundary::missing_tests;
use architecture_tests::source::{files, read};
use architecture_tests::text::{keys, texts_in_code};

const LANGUAGES: &str = "src/messaging/ui/locales/app";
/// Files without texts for people, although they look like it.
const EXCEPTIONS: [&str; 4] = [
    // Names of folders.
    "src/apps/desktop/src/folder.rs",
    // Pretended people for pictures.
    "src/apps/desktop/src/scenes.rs",
    "src/apps/desktop/src/pretended.rs",
    "src/apps/desktop/src/pretended_updates.rs",
];

fn screens() -> Vec<(String, String)> {
    let mut sources = files("src/messaging/ui/src", ".rs");
    sources.extend(files("src/apps/desktop/src", ".rs"));
    sources.retain(|(path, _)| !path.ends_with("_tests.rs"));
    sources
}

#[test]
fn texts_of_screens_come_from_language_files() {
    for (path, source) in screens() {
        if EXCEPTIONS.contains(&path.as_str()) {
            continue;
        }
        let texts = texts_in_code(&source);
        assert!(
            texts.is_empty(),
            "ADR-0034: {path} has {texts:?}. Use `tr!`"
        );
    }
}

#[test]
fn every_language_has_every_text_and_no_other() {
    let mut sources = String::new();
    for (_, source) in screens() {
        sources.push_str(&source);
    }
    let english = keys(&read(&format!("{LANGUAGES}/en.json")));
    assert!(english.len() > 50, "ADR-0034: found only {}", english.len());
    for key in &english {
        // Numbers of things have several texts: `check.days.one` and `check.days.other`.
        let family = key
            .rsplit_once('.')
            .map_or(key.as_str(), |(family, _)| family);
        let used = [key.as_str(), family].map(|key| sources.contains(&format!("\"{key}\"")));
        assert!(used.contains(&true), "ADR-0034: nothing uses `{key}`");
    }
    let listed = read("src/messaging/ui/locales/locales.json");
    for (path, language) in files(LANGUAGES, ".json") {
        let present = keys(&language);
        // Languages have different forms for one, a few and many things. All have `other`.
        let is_plural = |key: &String| {
            let form = key.rsplit('.').next().unwrap_or_default();
            ["one", "few", "many"].contains(&form)
        };
        let missing: Vec<_> = english
            .iter()
            .filter(|key| !present.contains(key) && !is_plural(key))
            .collect();
        let unknown: Vec<_> = present
            .iter()
            .filter(|key| !english.contains(key) && !is_plural(key))
            .collect();
        assert!(
            missing.is_empty() && unknown.is_empty(),
            "ADR-0034: {path} lacks {missing:?}, and has {unknown:?}"
        );
        let id = path
            .rsplit('/')
            .next()
            .unwrap_or_default()
            .trim_end_matches(".json");
        assert!(
            listed.contains(&format!("\"id\": \"{id}\"")),
            "ADR-0034: {id} is not in locales.json"
        );
    }
}

/// Otherwise a form would have no label, hint or place for problems.
#[test]
fn forms_use_the_one_field() {
    // The line for new messages is no form.
    let allowed = [
        "src/messaging/ui/src/fields.rs",
        "src/messaging/ui/src/chat.rs",
    ];
    for (path, source) in screens() {
        let draws = source.contains("text_input(") || source.contains("secret_input(");
        assert!(
            !draws || allowed.contains(&path.as_str()),
            "ADR-0035: {path} has its own input. Use `field`"
        );
    }
}

#[test]
fn easy_screens_keep_their_warnings() {
    let required = [
        "warnings_are_visible_without_pressing_anything",
        "messages_stay_new_while_the_window_is_in_the_background",
        "nobody_is_told_that_we_looked",
    ];
    let missing = missing_tests(&files("src", ".rs"), &required);
    assert!(missing.is_empty(), "ADR-0039: src lacks {missing:?}");
}
