// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Fixed vectors of the recovery phrase (ADR-0068). A library update must never change which words or
//! which key a written-down phrase gives. These are test values only, never a real phrase.

use alkanet_crypto_core::{AccountKey, PhraseCheck, PhraseKey, Signer};
use alkanet_crypto_signal::{Signatures, SigningKey, sha256};
use std::fmt::Write;
use std::time::Instant;

/// For each secret: the secret, the 12 words, the 64 derived bytes, and the public key of the account.
/// `tests/e2e/tests/attacks/phrase.rs` checks that `Phrase` writes and reads the same words.
const VECTORS: &str = include_str!("phrase_vectors.txt");
const WORDS: &str = include_str!("../../../../identity/core/src/eff_large_wordlist.txt");

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").expect("writing to a string works");
        text
    })
}

fn secret(text: &str) -> [u8; 16] {
    let bytes: Vec<u8> = (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&text[at..at + 2], 16).expect("hex"))
        .collect();
    bytes.try_into().expect("16 bytes")
}

/// The words written a second way, byte by byte, so that a mistake in `Phrase` does not hide here.
/// N = secret * 2^27 + check fills the low 155 bits of 20 bytes.
fn words(secret: &[u8; 16]) -> String {
    let mut number = [0_u8; 20];
    number[..16].copy_from_slice(secret);
    number[16..].copy_from_slice(&(Signatures.check(secret) << 5).to_be_bytes());
    let mut carry = 0_u8;
    for byte in &mut number {
        let next = *byte << 3;
        *byte = (*byte >> 5) | carry;
        carry = next;
    }
    let list: Vec<&str> = WORDS.lines().collect();
    let mut digits = [0_usize; 12];
    for digit in digits.iter_mut().rev() {
        let mut rest = 0_u32;
        for byte in &mut number {
            let wide = (rest << 8) | u32::from(*byte);
            *byte = u8::try_from(wide / 7776).expect("below 256");
            rest = wide % 7776;
        }
        *digit = usize::try_from(rest).expect("below 7776");
    }
    assert_eq!(number, [0; 20], "12 words hold the whole number");
    let words: Vec<&str> = digits.iter().map(|digit| list[*digit]).collect();
    words.join(" ")
}

/// What the code makes today from one secret, in the format of the vectors file.
fn computed(bytes: [u8; 16]) -> String {
    let key = SigningKey::from_phrase(&bytes);
    format!(
        "secret {}\nwords {}\nderived {}\npublic {}\n",
        hex(&bytes),
        words(&bytes),
        hex(key.save().expose()),
        hex(&key.public().0)
    )
}

#[test]
fn the_vectors_never_change() {
    let blocks: Vec<&str> = VECTORS
        .split("\n\n")
        .filter(|block| !block.starts_with('#'))
        .collect();
    assert!(blocks.len() >= 3, "at least three vectors");
    let secrets: Vec<&str> = blocks
        .iter()
        .map(|block| block.lines().next().unwrap().trim_start_matches("secret "))
        .collect();
    assert!(secrets.contains(&"00000000000000000000000000000000"));
    assert!(secrets.contains(&"ffffffffffffffffffffffffffffffff"));
    for (block, text) in blocks.iter().zip(secrets) {
        let expected = format!("{}\n", block.trim_end());
        assert_eq!(computed(secret(text)), expected, "the vector of {text}");
    }
}

#[test]
fn a_restored_key_is_the_same_as_one_from_the_phrase() {
    let from_phrase = SigningKey::from_phrase(&[9; 16]);
    let restored = SigningKey::restore(from_phrase.save().expose()).unwrap();
    assert_eq!(restored.public(), from_phrase.public());
    assert_ne!(
        SigningKey::from_phrase(&[8; 16]).public(),
        from_phrase.public()
    );
}

/// One HKDF and one ML-DSA key generation. Run with `--nocapture` to see the time.
#[test]
fn the_key_is_made_quickly() {
    let start = Instant::now();
    let rounds = 10_u32;
    for round in 0..rounds {
        let key = SigningKey::from_phrase(&[u8::try_from(round).unwrap(); 16]);
        assert_eq!(key.public().0.len(), 32);
    }
    let each = start.elapsed() / rounds;
    println!("a key from a phrase takes {each:?}");
    assert!(each.as_millis() < 50, "a key from a phrase took {each:?}");
}

/// An edited list would turn written-down phrases into other keys. It lives in `src/identity/core`, which
/// has no hash function of its own.
#[test]
fn the_word_list_is_the_eff_large_list() {
    let list = WORDS;
    let words: Vec<&str> = list.lines().collect();
    assert_eq!(words.len(), 7776);
    assert!(
        words.windows(2).all(|pair| pair[0] < pair[1]),
        "sorted and unique"
    );
    let allowed = |word: &&str| {
        word.bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'-')
    };
    assert!(words.iter().all(|word| !word.is_empty() && allowed(word)));
    assert_eq!(
        hex(&sha256(list.as_bytes())),
        "6d557f0693958fb5e650b68b5bee585eb82cf4da32965505c789e924743bc522"
    );
}
