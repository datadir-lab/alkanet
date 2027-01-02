// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Shows every scene in a pretended language that puts all texts in brackets. What has none was written in the
//! code. See ADR-0034.

use crate::pretended::Pretended;
use crate::scenes_capture::all;
use alkanet_envelope_core::Place;
use alkanet_messaging_ui::words::WORDS;
use alkanet_messaging_ui::{Backend, Screen, view};
use rune::{Env, Runtime};

/// What people wrote themselves.
fn of_people() -> Vec<String> {
    let typed = [
        "Ana",
        "Ben from the garden",
        "Lena from the choir",
        "somewhere",
        "relay.example:4600",
        "alkanet:pretended",
        "alkanet-public:pretended",
        "Picked the first beans too",
        crate::pretended_updates::OURS,
    ];
    let mut texts = typed.map(str::to_owned).to_vec();
    let updates = crate::pretended_updates::UPDATES.iter();
    texts.extend(updates.flat_map(|(_, name, text)| [(*name).to_owned(), (*text).to_owned()]));
    for chat in Pretended::default().chats() {
        let places = chat.messages.iter();
        let places = places.filter_map(|message| Place::read(&message.text));
        texts.extend(places.map(|place| place.name));
        texts.extend(chat.messages.into_iter().map(|message| message.text));
        texts.extend([chat.name, chat.claimed]);
    }
    texts
}

fn has_words(text: &str) -> bool {
    let letters = |part: &[char]| part.iter().all(|letter| letter.is_alphabetic());
    text.chars().collect::<Vec<_>>().windows(3).any(letters)
}

pub fn screen_for(scene: fn(&mut Screen), window: (f32, f32)) -> Runtime<Screen> {
    let mut screen = Screen::new(Box::new(|_| Ok(Box::new(Pretended::default()))), false, 12);
    scene(&mut screen);
    let env = Env {
        system_dark: true,
        scale: 1.0,
    };
    let mut runtime = Runtime::new(screen, view, window, env);
    runtime.frame(1.0);
    runtime
}

#[test]
fn every_text_on_every_screen_can_be_translated() {
    let pretended = WORDS.find_locale("en-XA").expect("this is a debug build");
    WORDS.set_locale(pretended);
    let of_people = of_people();
    let mut seen = 0;
    for (name, scene) in all() {
        for element in screen_for(*scene, (920.0, 2000.0)).elements() {
            for text in [element.text, element.label].into_iter().flatten() {
                let is_translated = text.starts_with('[') && text.ends_with(']');
                let is_fine = is_translated || !has_words(&text) || of_people.contains(&text);
                assert!(is_fine, "`{name}` shows a text from the code: {text}");
                seen += usize::from(is_translated);
            }
        }
    }
    assert!(seen > 100, "only {seen} texts were seen");
}
