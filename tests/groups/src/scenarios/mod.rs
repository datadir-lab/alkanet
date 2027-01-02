// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The scenarios S1 to S15. Each one runs for any candidate.

mod members;
mod random;
mod rights;
mod splits;

pub use members::{s1, s2, s9, s10};
pub use random::s14;
pub use rights::{s3, s4, s13, s15};
pub use splits::{s5, s6, s7, s8, s11, s12};
