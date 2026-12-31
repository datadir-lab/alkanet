// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Secret bytes that cannot be printed, copied or compared, and are erased when dropped. See ADR-0059.
//!
//! Cloning does not compile:
//!
//! ```compile_fail
//! let secret = alkanet_crypto_core::Secret::new(vec![1, 2, 3]);
//! let copy = secret.clone();
//! ```
//!
//! Copying does not compile either, so a secret can only be moved:
//!
//! ```compile_fail
//! let secret = alkanet_crypto_core::Secret::new(vec![1, 2, 3]);
//! let moved = secret;
//! let again = secret;
//! ```
//!
//! Comparing does not compile, because it would not take the same time for every value:
//!
//! ```compile_fail
//! let secret = alkanet_crypto_core::Secret::new(vec![1, 2, 3]);
//! let other = alkanet_crypto_core::Secret::new(vec![1, 2, 3]);
//! let same = secret == other;
//! ```
//!
//! Printing with `{}` does not compile:
//!
//! ```compile_fail
//! let secret = alkanet_crypto_core::Secret::new(vec![1, 2, 3]);
//! let text = format!("{secret}");
//! ```
//!
//! And `{:?}` shows only the name:
//!
//! ```
//! let secret = alkanet_crypto_core::Secret::new(vec![1, 2, 3]);
//! assert_eq!(format!("{secret:?}"), "Secret(..)");
//! ```

use alloc::vec::Vec;
use core::fmt;
use zeroize::Zeroizing;

/// Bytes that only a [`crate::Vault`] may keep, such as private keys and sessions.
///
/// Erasing is best effort: the compiler, the allocator, swap and libraries can keep copies.
pub struct Secret(Zeroizing<Vec<u8>>);

impl Secret {
    /// Takes the bytes over, without copying them.
    #[must_use]
    pub fn new(bytes: Vec<u8>) -> Self {
        Self(Zeroizing::new(bytes))
    }

    /// Copies the bytes into a new secret.
    #[must_use]
    pub fn copy_from(bytes: &[u8]) -> Self {
        Self::new(bytes.to_vec())
    }

    /// The secret bytes. Do not keep, print or compare them.
    #[must_use]
    pub fn expose(&self) -> &[u8] {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Secret(..)")
    }
}
