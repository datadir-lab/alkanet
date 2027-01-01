// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The recovery phrase with the real checksum and key: it writes and reads the fixed vectors of
//! `src/crypto/adapters/signal/tests/phrase_vectors.txt` (ADR-0068).

use alkanet_crypto_core::{Random, Signer};
use alkanet_crypto_signal::{Signatures, SigningKey};
use alkanet_identity_core::Phrase;
use std::fmt::Write;

const VECTORS: &str =
    include_str!("../../../../src/crypto/adapters/signal/tests/phrase_vectors.txt");

/// Writes these 16 bytes, like a random source that happened to give them.
struct Given([u8; 16]);

impl Random for Given {
    fn fill(&mut self, bytes: &mut [u8]) {
        bytes.copy_from_slice(&self.0);
    }
}

fn field<'a>(block: &'a str, name: &str) -> &'a str {
    let line = block
        .lines()
        .find(|line| line.starts_with(name))
        .expect("every field is there");
    &line[name.len() + 1..]
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").expect("writing to a string works");
        text
    })
}

#[test]
fn the_phrase_writes_and_reads_the_vectors() {
    let blocks: Vec<&str> = VECTORS
        .split("\n\n")
        .filter(|block| !block.starts_with('#'))
        .collect();
    assert!(blocks.len() >= 3);
    for block in blocks {
        let text = field(block, "secret");
        let secret: Vec<u8> = (0..32)
            .step_by(2)
            .map(|at| u8::from_str_radix(&text[at..at + 2], 16).expect("hex"))
            .collect();
        let given = Given(secret.try_into().expect("16 bytes"));
        let written = Phrase::create(&mut { given }, &Signatures);
        assert_eq!(written.words().as_str(), field(block, "words"), "{text}");
        let messy = field(block, "words").to_uppercase().replace(' ', "\n\t ");
        let read = Phrase::read(&messy, &Signatures).expect("the vector is a phrase");
        let key: SigningKey = read.key();
        assert_eq!(hex(&key.public().0), field(block, "public"), "{text}");
    }
}
