// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Chooses how messages travel, see ADR-0013: they wait instead of using a weaker route.

#![no_std]

extern crate alloc;

mod call;
mod mode;
mod queue;
mod relay;

pub use call::call_address;
pub use mode::Mode;
pub use queue::Queue;
pub use relay::{address, key, read_key, with_key, write_key};
