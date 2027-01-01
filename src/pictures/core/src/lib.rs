// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Pixels, and the questions to the program that decodes pictures. See ADR-0041.

#![no_std]

extern crate alloc;

mod origin;
mod pixels;
mod portrait;
mod questions;

pub use origin::turn_of;
pub use pixels::{Pixels, Turn};
pub use portrait::{PORTRAIT_BYTES, PORTRAIT_SIDE, is_portrait};
pub use questions::{Answer, Job, Trouble};
