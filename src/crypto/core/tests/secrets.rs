// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Secrets show none of their bytes when printed for a log (ADR-0063).

use alkanet_crypto_core::{AnswerKey, Secret};

/// A fixed test byte, written in all the ways that a log could show it.
const BYTE: u8 = 0xa7;

fn shows_a_byte(text: &str) -> bool {
    let forms = [
        format!("{BYTE}"),
        format!("{BYTE:02x}"),
        format!("{BYTE:02X}"),
    ];
    forms.iter().any(|form| text.contains(form.as_str()))
        || text.chars().any(|c| c.is_ascii_digit())
}

#[test]
fn secrets_show_none_of_their_bytes() {
    let printed = [
        format!("{:?}", Secret::new(vec![BYTE; 32])),
        format!("{:#?}", Secret::copy_from(&[BYTE; 64])),
        format!("{:?}", AnswerKey::new([BYTE; 32])),
        format!("{:#?}", AnswerKey::new([BYTE; 32])),
    ];
    for text in &printed {
        assert!(!shows_a_byte(text), "{text}");
    }
    assert_eq!(printed[0], "Secret(..)");
    assert_eq!(printed[2], "AnswerKey(..)");
}

#[test]
fn a_secret_gives_back_its_bytes_only_when_asked() {
    let secret = Secret::new(vec![1, 2, 3]);
    assert_eq!(secret.expose(), [1, 2, 3]);
    assert_eq!(AnswerKey::new([BYTE; 32]).expose(), &[BYTE; 32]);
}
