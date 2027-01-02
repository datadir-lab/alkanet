// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

use crate::samples::{SAMPLES, Samples, view};
use crate::{SIZE, chats};
use rune::{Env, Key, KeyEvent, Runtime};

fn env() -> Env {
    Env {
        system_dark: false,
        scale: 1.0,
    }
}

#[test]
fn text_typed_into_a_sample_field_arrives_in_that_field() {
    let mut runtime = Runtime::new(Samples::default(), view, SIZE, env());
    runtime.frame(0.0);
    let (x, y) = runtime
        .find("field-english")
        .expect("the first field is shown");
    runtime.pointer_down(x, y);
    runtime.pointer_up(x, y);
    runtime.key(KeyEvent::from(Key::Text("Kŕdeľ 👋🏽".to_owned())));
    runtime.frame(1.0 / 60.0);
    assert_eq!(runtime.state.fields[0].text, "Kŕdeľ 👋🏽");
}

#[test]
fn every_language_has_a_sample_and_an_empty_field() {
    let samples = Samples::default();
    assert_eq!(samples.fields.len(), SAMPLES.len());
    for key in [
        "slovak", "arabic", "hebrew", "hindi", "japanese", "korean", "thai", "emoji",
    ] {
        assert!(
            SAMPLES.iter().any(|(sample, _, _)| *sample == key),
            "{key} is missing"
        );
    }
}

#[test]
fn the_chat_list_shows_the_pretended_people() {
    let mut runtime = Runtime::new(chats(), alkanet_messaging_ui::view, SIZE, env());
    runtime.frame(0.0);
    assert!(runtime.state.is_connected(), "the chats start open");
    assert!(
        runtime.find("contact-0").is_some(),
        "the first chat is listed"
    );
}

#[test]
fn the_conversation_has_a_composer() {
    let mut runtime = Runtime::new(
        crate::chats::conversation(),
        alkanet_messaging_ui::view,
        SIZE,
        env(),
    );
    runtime.frame(0.0);
    assert!(runtime.find("draft").is_some(), "the composer is shown");
}
