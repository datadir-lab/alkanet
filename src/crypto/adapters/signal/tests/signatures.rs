// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Attacks on signatures. See ADR-0024.

use alkanet_crypto_core::{
    AccountKey, Identity, IdentitySigner, PublicKey, Random, Signer, Verifier,
};
use alkanet_crypto_signal::{SignalSessions, Signatures, SigningKey};
use libcrux_ml_dsa::ml_dsa_65;
use libsignal_protocol::{KeyPair, PublicKey as CurveKey};
use rand_core::{CryptoRng, RngCore};

const STATEMENT: &[u8] = b"a list of devices";
/// Where the parts of a signature start: Curve25519 key, ML-DSA key, and one signature of each.
const PARTS: [usize; 5] = [0, 32, 1984, 2048, 5357];

struct Numbers(u8);

impl Random for Numbers {
    fn fill(&mut self, bytes: &mut [u8]) {
        for byte in bytes {
            self.0 = self.0.wrapping_mul(5).wrapping_add(17);
            *byte = self.0;
        }
    }
}

impl RngCore for Numbers {
    fn next_u32(&mut self) -> u32 {
        7
    }

    fn next_u64(&mut self) -> u64 {
        7
    }

    fn fill_bytes(&mut self, bytes: &mut [u8]) {
        self.fill(bytes);
    }
}

impl CryptoRng for Numbers {}

fn signed_by(start: u8) -> (PublicKey, Vec<u8>) {
    let mut random = Numbers(start);
    let key = SigningKey::create(&mut random);
    (key.public(), key.sign(STATEMENT, &mut random))
}

#[test]
fn a_signature_counts_for_one_key_and_one_statement() {
    let (ada, signature) = signed_by(1);
    let (ben, _) = signed_by(2);
    assert_eq!((ada.0.len(), signature.len()), (32, PARTS[4]));
    assert!(Signatures.is_signed(&ada, STATEMENT, &signature));
    assert!(!Signatures.is_signed(&ben, STATEMENT, &signature));
    assert!(!Signatures.is_signed(&ada, b"a list of device", &signature));
    assert!(!Signatures.is_signed(&ada, b"", &signature));
}

/// Someone who can forge one method, for example with a quantum computer, still has to break the other.
#[test]
fn both_signatures_must_be_valid() {
    let (ada, good) = signed_by(1);
    let mut random = Numbers(1);
    let key = SigningKey::create(&mut random);
    let other_statement = key.sign(b"another list", &mut random);
    let (mallory, forged) = signed_by(2);
    for part in PARTS.windows(2) {
        let range = part[0]..part[1];
        for source in [&other_statement, &forged] {
            let mut mixed = good.clone();
            mixed[range.clone()].copy_from_slice(&source[range.clone()]);
            if mixed != good {
                assert!(!Signatures.is_signed(&ada, STATEMENT, &mixed), "{range:?}");
                assert!(!Signatures.is_signed(&mallory, STATEMENT, &mixed));
            }
        }
        let mut without = good.clone();
        without[range].fill(0);
        assert!(!Signatures.is_signed(&ada, STATEMENT, &without));
    }
}

/// The thief names the victim, and signs correctly in every other way.
#[test]
fn a_thief_cannot_bring_their_own_keys() {
    let (ada, _) = signed_by(1);
    let mut random = Numbers(3);
    let curve = KeyPair::generate(&mut random);
    let lattice = ml_dsa_65::generate_key_pair([3; 32]);
    let context = b"Alkanet statement 1";
    let sign = |claimed: &PublicKey, random: &mut Numbers| {
        let message = [&context[..], &claimed.0, STATEMENT].concat();
        let first = curve.calculate_signature(&message, random).unwrap();
        let second = ml_dsa_65::sign(&lattice.signing_key, &message, context, [3; 32]).unwrap();
        let keys = [
            curve.public_key.public_key_bytes(),
            lattice.verification_key.as_slice(),
        ];
        [&keys.concat(), &*first, second.as_slice()].concat()
    };
    let forged = sign(&ada, &mut random);
    assert_eq!(forged.len(), PARTS[4]);
    assert!(!Signatures.is_signed(&ada, STATEMENT, &forged));
}

#[test]
fn a_changed_or_cut_signature_is_refused() {
    let (ada, good) = signed_by(1);
    for position in (0..good.len()).step_by(7).chain(PARTS[2]..PARTS[3]) {
        for bit in [1, 0x80] {
            let mut changed = good.clone();
            changed[position] ^= bit;
            assert!(
                !Signatures.is_signed(&ada, STATEMENT, &changed),
                "{position}"
            );
        }
    }
    for length in [0, 1, PARTS[1], PARTS[2], PARTS[3], PARTS[4] - 1] {
        assert!(!Signatures.is_signed(&ada, STATEMENT, &good[..length]));
    }
    assert!(!Signatures.is_signed(&ada, STATEMENT, &[&good[..], &[0]].concat()));
    assert!(!Signatures.is_signed(&PublicKey(Vec::new()), STATEMENT, &good));
}

#[test]
fn a_saved_key_is_the_same_key() {
    let key = SigningKey::create(&mut Numbers(1));
    let restored = SigningKey::restore(key.save().expose()).unwrap();
    assert_eq!(restored.public(), key.public());
    let signature = restored.sign(STATEMENT, &mut Numbers(9));
    assert!(Signatures.is_signed(&key.public(), STATEMENT, &signature));
    assert!(SigningKey::restore(&key.save().expose()[1..]).is_err());
}

#[test]
fn an_identity_signs_statements_and_nothing_else() {
    let mut random = Numbers(1);
    let ada = SignalSessions::new(&mut random);
    let ben = SignalSessions::new(&mut random);
    let signature = ada.sign_as_identity(STATEMENT, &mut random);
    let valid = |by, statement, signature: &[u8]| {
        Signatures.is_signed_by_identity(by, statement, signature)
    };
    assert!(valid(ada.identity(), STATEMENT, &signature));
    assert!(!valid(ben.identity(), STATEMENT, &signature));
    assert!(!valid(ada.identity(), b"another list", &signature));
    assert!(!valid(ada.identity(), STATEMENT, &signature[1..]));
    for position in 0..signature.len() {
        let mut changed = signature.clone();
        changed[position] ^= 0x80;
        assert!(!valid(ada.identity(), STATEMENT, &changed), "{position}");
    }
}

/// Signal's library signs one-time keys with the same key.
#[test]
fn an_identity_marks_statements_as_such() {
    let mut random = Numbers(1);
    let ada = SignalSessions::new(&mut random);
    let signature = ada.sign_as_identity(STATEMENT, &mut random);
    let key = CurveKey::deserialize(&ada.identity().0).unwrap();
    assert!(!key.verify_signature(STATEMENT, &signature));
}

/// Such keys have no private part, and would let one signature count for many statements.
#[test]
fn weak_keys_and_second_forms_are_refused() {
    let mut random = Numbers(1);
    let ada = SignalSessions::new(&mut random);
    let signature = ada.sign_as_identity(STATEMENT, &mut random);
    let mut second_form = ada.identity();
    second_form.0[32] |= 0x80;
    let weak = |first| {
        let mut key = [0; 33];
        (key[0], key[1]) = (5, first);
        Identity(key)
    };
    for by in [second_form, weak(0), weak(1), Identity([0; 33])] {
        for signature in [&signature[..], &[0; 64]] {
            assert!(!Signatures.is_signed_by_identity(by, STATEMENT, signature));
        }
    }
}

/// `signature.hex` has a public key and a signature. They were made from the same secret with Python's
/// `cryptography` 51.0.1, and with a separate calculation for Curve25519.
#[test]
fn other_implementations_agree() {
    let text: String = include_str!("signature.hex").split_whitespace().collect();
    let byte = |start| u8::from_str_radix(&text[start..start + 2], 16).unwrap();
    let bytes: Vec<u8> = (0..text.len()).step_by(2).map(byte).collect();
    let (public, signature) = bytes.split_at(32);
    let secret: Vec<u8> = (0..64).collect();
    let key = SigningKey::restore(&secret).unwrap();
    assert_eq!(key.public().0, public);
    assert!(Signatures.is_signed(&key.public(), STATEMENT, signature));
}
