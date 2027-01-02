// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The texts and steps of the phrase in the command line, with a fixed test phrase that no account uses.

use super::*;
use alkanet_crypto_core::{AccountKey, PhraseKey};
use alkanet_crypto_signal::{SignalSessions, SigningKey};
use alkanet_crypto_vault::Cost;
use alkanet_envelope_core::Writer;
use alkanet_messaging_core::{Place, Profile};
use alkanet_messaging_driver::now;
use alkanet_routes_core::Mode;
use std::time::Instant;

/// Words of a test phrase, never of a real account.
const WORDS: &str =
    "abacus abdomen abdominal abide abiding ability ablaze able abnormal abrasion abrasive abreast";

/// Holds [`WORDS`] and always asks for words 2, 5 and 9.
struct Test {
    pending: bool,
}

impl Holder for Test {
    fn words(&mut self) -> Option<Zeroizing<String>> {
        self.pending.then(|| Zeroizing::new(WORDS.to_owned()))
    }

    fn ask(&mut self) -> Option<[usize; 3]> {
        self.pending.then_some([2, 5, 9])
    }

    fn answer(&mut self, typed: [&str; 3]) -> Result<(), NotWritten> {
        if typed == ["abdomen", "ability", "abnormal"] {
            self.pending = false;
            Ok(())
        } else {
            Err(NotWritten::Wrong([2, 5, 9]))
        }
    }
}

fn run(holder: &mut impl Holder, typed: &[&str]) -> String {
    let mut typed = typed.iter().map(|line| Zeroizing::new((*line).to_owned()));
    let mut out = Vec::new();
    show(holder, &mut || typed.next(), &mut out).expect("memory can be written");
    String::from_utf8(out).expect("text")
}

#[test]
fn the_words_come_once_numbered_with_the_warning_and_are_cleared() {
    let mut holder = Test { pending: true };
    let out = run(&mut holder, &["later"]);
    for (number, word) in (1..).zip(WORDS.split(' ')) {
        assert_eq!(out.matches(word).count(), 1, "{word} once");
        assert!(out.contains(&format!("{number:>4}  {word}\n")));
    }
    assert!(out.contains(WARNING));
    assert!(
        out.contains(&format!("{CLEAR}{CLEARED}")),
        "cleared after `later`"
    );
    assert!(out.ends_with(&format!("{CLEARED}\n")));
    assert!(holder.pending);
}

#[test]
fn a_wrong_word_is_tried_again_and_the_right_ones_end_it() {
    let mut holder = Test { pending: true };
    let out = run(
        &mut holder,
        &[
            "abdomen ability abrasion",
            "two words",
            " abdomen  ability abnormal ",
        ],
    );
    assert_eq!(
        out.matches(WRONG).count(),
        2,
        "a wrong word and a wrong count"
    );
    assert!(!holder.pending);
    assert!(out.contains(WRITTEN));
    assert!(out.ends_with(&format!("{CLEAR}{CLEARED}\n")));
    assert_eq!(run(&mut holder, &[]), format!("{GONE}\n"));
}

/// T44: nothing goes to the clipboard, neither through a library nor through the terminal (OSC 52).
#[test]
fn the_words_never_go_to_the_clipboard() {
    let out = run(&mut Test { pending: true }, &["later"]);
    assert!(!out.contains("\x1b]52"));
    let manifest = include_str!("../Cargo.toml");
    for library in ["clipboard", "arboard", "copypasta", "cli-clipboard"] {
        assert!(!manifest.contains(library), "{library}");
    }
    let sources = [include_str!("phrase.rs"), include_str!("main.rs")];
    assert!(sources.iter().all(|source| !source.contains("]52;")));
}

#[test]
fn the_words_come_again_only_with_the_passphrase() {
    let cheap = Cost {
        memory: 64,
        passes: 1,
        lanes: 4,
    };
    let vault = PassphraseVault::create("test passphrase 1", cheap, &mut SystemRandom).unwrap();
    let guard = Guard(alkanet_crypto_core::Vault::lock(&vault, &mut SystemRandom).unwrap());
    let ask = |typed: &[&str]| {
        let mut typed = typed.iter().map(|line| Zeroizing::new((*line).to_owned()));
        let mut out = Vec::new();
        let admitted = guard.admits(&mut || typed.next(), &mut out).unwrap();
        (admitted, String::from_utf8(out).unwrap())
    };
    let (admitted, out) = ask(&["wrong one", "test passphrase 1"]);
    assert!(admitted && out.matches("is wrong").count() == 1);
    let (admitted, out) = ask(&["a", "b", "c", "test passphrase 1"]);
    assert!(!admitted && out.contains("three wrong"));
    assert!(!ask(&[]).0);
}

fn client() -> Client<SignalSessions> {
    let profile = Profile {
        name: "Test".to_owned(),
        relay: "127.0.0.1:1#key".to_owned(),
    };
    let sessions = SignalSessions::new(&mut SystemRandom);
    Client::new(sessions, profile, Mode::Fast, now(&mut SystemRandom))
}

/// With real keys: creating an account with a phrase, and moving an old one to a phrase, are fast.
#[test]
fn making_and_moving_a_phrase_is_fast() {
    let started = Instant::now();
    let mut client = client();
    let made = started.elapsed();
    assert!(client.phrase_pending());
    let mut saved = client.everything().unwrap();
    let place = Place {
        chat: None,
        key: vec![9],
    };
    let record = saved[&place].clone();
    let secret: [u8; 16] = record[record.len() - 16..].try_into().unwrap();
    let old = Writer::new()
        .byte(1)
        .sized(SigningKey::from_phrase(&secret).save().expose());
    saved.insert(place, old.finish());
    let started = Instant::now();
    let moved = Client::<SignalSessions>::restore(&saved, now(&mut SystemRandom));
    let moved = moved.unwrap().unwrap();
    let moving = started.elapsed();
    assert!(moved.phrase_pending() && moved.changes().unwrap().records.len() >= 2);
    println!("time: account with a phrase {made:?}, move to a phrase {moving:?}");
    assert!(
        made.as_millis() < 1_000 && moving.as_millis() < 1_000,
        "far above 100 ms"
    );
    let asked = Holder::ask(&mut client).unwrap();
    let wrong = Holder::answer(&mut client, ["", "", ""]);
    assert!(wrong.is_err() && asked.iter().all(|at| *at <= 12));
}
