// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! One-to-one chats. See the slice's README for how an app drives this.

#![no_std]

extern crate alloc;

mod client;
mod contact;
mod receive;
mod work;

pub use client::{Client, CommandError, Profile};
pub use contact::{Contact, Message, State};
pub use work::Request;
