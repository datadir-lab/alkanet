// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Encrypted sessions, using Signal's library (ADR-0016), signatures for accounts (ADR-0024), and requests to
//! relays (ADR-0027).

mod convert;
mod hash;
mod keys;
mod own_keys;
mod phrase;
mod public_keys;
mod random;
mod requests;
mod reusable;
mod saved;
mod sessions;
mod signatures;
mod store;
mod wrapping;

pub use hash::sha256;
pub use random::SystemRandom;
pub use requests::{RelayIdentity, Requests};
pub use sessions::SignalSessions;
pub use signatures::{Signatures, SigningKey};
