// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The checksum of a recovery phrase and the keys made from it, with HKDF-SHA256 (RFC 5869). See ADR-0068.

use crate::signatures::SigningKey;
use alkanet_crypto_core::{PHRASE_SECRET, PhraseCheck, PhraseKey};
use hkdf::Hkdf;
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

/// Every use of a phrase has its own label. These never change: a phrase on paper must give the same
/// keys in every version. A new use needs a new label, a new format a new number.
pub(crate) mod labels {
    /// The checksum in the last 27 bits of a phrase.
    pub const CHECK: &[u8] = b"Alkanet phrase check 1";
    /// The recovery key of the account.
    pub const RECOVERY_KEY: &[u8] = b"Alkanet recovery key 1";
    /// The key of the encrypted backup of contacts.
    #[allow(
        dead_code,
        reason = "the backup will use it; listed now so that nothing else takes it"
    )]
    pub const BACKUP_KEY: &[u8] = b"Alkanet backup key 1";
}

/// 27 bits: with 128 random ones they make 155, which 12 words of 7776 hold.
const CHECK_BITS: u32 = 27;

/// 64 bytes from the secret of a phrase, for the use that `label` names. The salt is empty.
pub(crate) fn derive(secret: &[u8; PHRASE_SECRET], label: &[u8]) -> Zeroizing<[u8; 64]> {
    let mut out = Zeroizing::new([0; 64]);
    Hkdf::<Sha256>::new(None, secret)
        .expand(label, &mut *out)
        .expect("64 bytes are far below the limit of HKDF-SHA256");
    out
}

impl PhraseCheck for crate::Signatures {
    fn check(&self, secret: &[u8; PHRASE_SECRET]) -> u32 {
        let hash = Sha256::new()
            .chain_update(labels::CHECK)
            .chain_update(secret)
            .finalize();
        u32::from_be_bytes([hash[0], hash[1], hash[2], hash[3]]) >> (32 - CHECK_BITS)
    }
}

impl PhraseKey for SigningKey {
    /// The first 32 bytes are the Curve25519 key, the last 32 the seed of ML-DSA-65: the layout that
    /// [`alkanet_crypto_core::AccountKey::save`] writes, so the key is made the same way as a restored one.
    fn from_phrase(secret: &[u8; PHRASE_SECRET]) -> Self {
        Self::with(derive(secret, labels::RECOVERY_KEY))
    }
}

#[cfg(test)]
mod tests {
    use super::{derive, labels};

    #[test]
    fn each_use_of_a_phrase_gets_other_bytes() {
        let secret = [7; 16];
        let recovery = derive(&secret, labels::RECOVERY_KEY);
        let backup = derive(&secret, labels::BACKUP_KEY);
        assert_ne!(*recovery, *backup);
        assert_ne!(recovery[..32], recovery[32..]);
    }

    /// RFC 5869, test case 3: SHA-256 with an empty salt and an empty label.
    #[test]
    fn it_is_hkdf_sha256() {
        let ikm = [0x0b; 22];
        let mut okm = [0; 42];
        hkdf::Hkdf::<sha2::Sha256>::new(None, &ikm)
            .expand(&[], &mut okm)
            .unwrap();
        assert_eq!(okm[..4], [0x8d, 0xa4, 0xe7, 0x75]);
        assert_eq!(okm[38..], [0xb6, 0x1a, 0x96, 0xc8]);
    }
}
