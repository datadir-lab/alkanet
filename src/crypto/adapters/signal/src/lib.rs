// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Encrypted sessions, using Signal's library. See ADR-0016.

mod convert;
mod keys;
mod public_keys;
mod random;
mod saved;
mod sessions;
mod store;
mod wrapping;

pub use random::SystemRandom;
pub use sessions::SignalSessions;
