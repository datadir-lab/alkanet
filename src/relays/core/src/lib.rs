// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Mailboxes for envelopes. A relay knows addresses, times and sizes, and nothing about people.

#![no_std]

extern crate alloc;

mod mailboxes;
mod protocol;

pub use mailboxes::{Limits, Mailboxes};
pub use protocol::{MAX_MESSAGE, Refusal, Request, Response, Secret};
