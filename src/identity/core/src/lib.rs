// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Invites: what someone needs to write to us for the first time.

#![no_std]

extern crate alloc;

mod invite;
mod text;

pub use invite::Invite;
