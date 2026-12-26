// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Signatures of accounts and main devices: Curve25519 and ML-DSA-65 (FIPS 204) together. See ADR-0024.

use crate::convert::key;
use crate::random::Source;
use alkanet_crypto_core::{CryptoError, Identity, PublicKey, Random, Signer, Verifier};
use libcrux_ml_dsa::ml_dsa_65;
use libsignal_protocol::{PrivateKey, PublicKey as CurveKey};
use sha2::{Digest, Sha256};
use zeroize::{Zeroize, Zeroizing};

/// Tied into the hash or signature, so that nothing made for one purpose counts for another.
const PUBLIC_KEY: &[u8] = b"Alkanet public key 1";
const STATEMENT: &[u8] = b"Alkanet statement 1";
const IDENTITY: &[u8] = b"Alkanet identity statement 1";

const SECRET: usize = 32;
const CURVE_KEY: usize = 32;
const CURVE_SIGNATURE: usize = 64;
const LATTICE_KEY: usize = 1952;
const LATTICE_SIGNATURE: usize = 3309;

/// A private key that signs with both methods.
pub struct SigningKey {
    /// 32 random bytes for each method.
    secret: Zeroizing<[u8; 2 * SECRET]>,
    public: PublicKey,
}

/// The private keys of both methods, only while they are used.
struct Expanded {
    curve: PrivateKey,
    lattice: ml_dsa_65::MLDSA65KeyPair,
}

impl Drop for Expanded {
    fn drop(&mut self) {
        self.lattice.signing_key.as_mut_slice().zeroize();
    }
}

impl SigningKey {
    #[must_use]
    pub fn new(random: &mut dyn Random) -> Self {
        let mut secret = Zeroizing::new([0; 2 * SECRET]);
        random.fill(&mut *secret);
        Self::with(secret)
    }

    /// Reads what [`SigningKey::save`] wrote.
    ///
    /// # Errors
    /// If the length is wrong. Any other damage gives another key.
    pub fn restore(saved: &[u8]) -> Result<Self, CryptoError> {
        let secret = saved.try_into().map_err(|_| CryptoError::Invalid)?;
        Ok(Self::with(Zeroizing::new(secret)))
    }

    /// The private key. Only a [`alkanet_crypto_core::Vault`] may keep it.
    #[must_use]
    pub fn save(&self) -> Zeroizing<Vec<u8>> {
        Zeroizing::new(self.secret.to_vec())
    }

    fn with(secret: Zeroizing<[u8; 2 * SECRET]>) -> Self {
        let public = hash(&public_keys(&expand(&secret)));
        Self { secret, public }
    }
}

fn expand(secret: &[u8; 2 * SECRET]) -> Expanded {
    let (curve, lattice) = secret.split_at(SECRET);
    let mut seed = [0; SECRET];
    seed.copy_from_slice(lattice);
    let expanded = Expanded {
        curve: PrivateKey::deserialize(curve).expect("any 32 bytes are a private key"),
        lattice: ml_dsa_65::generate_key_pair(seed),
    };
    seed.zeroize();
    expanded
}

/// Both public keys, one after the other.
fn public_keys(keys: &Expanded) -> Vec<u8> {
    let curve = keys.curve.public_key().expect("every key has a public one");
    let lattice = keys.lattice.verification_key.as_slice();
    [curve.public_key_bytes(), lattice].concat()
}

/// Stands for both keys. Nobody can exchange one of them alone.
fn hash(keys: &[u8]) -> PublicKey {
    let hash = Sha256::new().chain_update(PUBLIC_KEY).chain_update(keys);
    PublicKey(hash.finalize().to_vec())
}

/// What both methods sign. It names the pair of keys, so that no half can be used elsewhere.
fn message(by: &PublicKey, statement: &[u8]) -> Vec<u8> {
    [STATEMENT, &by.0, statement].concat()
}

impl Signer for SigningKey {
    fn public(&self) -> PublicKey {
        self.public.clone()
    }

    /// Returns both public keys and both signatures.
    ///
    /// # Panics
    /// Never in practice. ML-DSA tries again and again, and gives up with a chance far below 2 to the -128.
    fn sign(&self, statement: &[u8], random: &mut dyn Random) -> Vec<u8> {
        let keys = expand(&self.secret);
        let message = message(&self.public, statement);
        let curve = keys
            .curve
            .calculate_signature(&message, &mut Source(random))
            .expect("signing cannot fail");
        let mut fresh = [0; 32];
        random.fill(&mut fresh);
        let lattice = ml_dsa_65::sign(&keys.lattice.signing_key, &message, STATEMENT, fresh)
            .expect("the context is short, and signing always ends");
        [&public_keys(&keys), &*curve, lattice.as_slice()].concat()
    }
}

/// Checks the signatures of [`SigningKey`] and [`crate::SignalSessions`].
#[derive(Clone, Copy, Debug, Default)]
pub struct Signatures;

impl Verifier for Signatures {
    fn is_signed(&self, by: &PublicKey, statement: &[u8], signature: &[u8]) -> bool {
        both_valid(by, statement, signature).unwrap_or(false)
    }

    fn is_signed_by_identity(&self, by: Identity, statement: &[u8], signature: &[u8]) -> bool {
        let message = identity_message(statement);
        key(by).is_ok_and(|key| curve_valid(key.public_key(), &message, signature))
    }
}

/// Returns `None` if a part is missing.
fn both_valid(by: &PublicKey, statement: &[u8], signature: &[u8]) -> Option<bool> {
    let (keys, signatures) = signature.split_at_checked(CURVE_KEY + LATTICE_KEY)?;
    if hash(keys) != *by {
        return None;
    }
    let (curve_key, lattice_key) = keys.split_at_checked(CURVE_KEY)?;
    let (curve, lattice) = signatures.split_at_checked(CURVE_SIGNATURE)?;
    let curve_key = CurveKey::from_djb_public_key_bytes(curve_key).ok()?;
    let lattice_key = ml_dsa_65::MLDSA65VerificationKey::new(lattice_key.try_into().ok()?);
    let lattice = <[u8; LATTICE_SIGNATURE]>::try_from(lattice).ok()?;
    let lattice = ml_dsa_65::MLDSA65Signature::new(lattice);
    let message = message(by, statement);
    let curve_valid = curve_valid(&curve_key, &message, curve);
    let lattice_valid = ml_dsa_65::verify(&lattice_key, &message, STATEMENT, &lattice).is_ok();
    Some(curve_valid && lattice_valid)
}

/// Some keys have several forms, and a few accept signatures that nobody made. Neither is allowed.
fn curve_valid(key: &CurveKey, message: &[u8], signature: &[u8]) -> bool {
    key.is_canonical() && key.verify_signature(message, signature)
}

/// Signal's library signs one-time keys with the same key. Those start with other bytes.
pub fn identity_message(statement: &[u8]) -> Vec<u8> {
    [IDENTITY, statement].concat()
}
