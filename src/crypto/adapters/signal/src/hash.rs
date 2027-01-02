// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Hashes of files, and of events in a chain (ADR-0072).

use crate::sessions::SignalSessions;
use alkanet_crypto_core::Hasher;
use sha2::{Digest, Sha256};

/// To compare a file with a known hash.
#[must_use]
pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

impl Hasher for SignalSessions {
    fn hash(&self, label: &[u8], bytes: &[u8]) -> [u8; 32] {
        Sha256::new()
            .chain_update(label)
            .chain_update(bytes)
            .finalize()
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::sha256;
    use crate::{SignalSessions, SystemRandom};
    use alkanet_crypto_core::Hasher;

    /// Every version has to agree on the hash of an event in a chain (ADR-0072).
    #[test]
    fn events_in_a_chain_are_hashed_with_sha_256_after_the_label() {
        let sessions = SignalSessions::new(&mut SystemRandom);
        assert_eq!(sessions.hash(b"ab", b"c"), sha256(b"abc"));
        assert_ne!(sessions.hash(b"ab", b"c"), sessions.hash(b"ab", b"d"));
    }

    /// The example in FIPS 180-2.
    #[test]
    fn it_is_sha_256() {
        let sum = sha256(b"abc");
        assert_eq!(sum[..4], [0xba, 0x78, 0x16, 0xbf]);
        assert_eq!(sum[28..], [0xf2, 0x00, 0x15, 0xad]);
    }
}
