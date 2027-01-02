// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A hash, for the slices that must not use cryptographic crates themselves (ADR-0016).

use sha2::{Digest, Sha256};

/// The SHA-256 of these bytes. It shows whether bytes were changed or mixed up, and proves nothing about who
/// wrote them.
#[must_use]
pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}
