// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The message format, see `docs/protocol/message-format.md`.

#![no_std]

extern crate alloc;
#[cfg(test)]
extern crate std;

mod about;
mod account_parts;
mod bytes;
mod call;
mod chain;
mod devices;
mod envelope;
mod event;
mod forwarded;
mod life;
mod lists;
mod newer;
mod once;
mod padding;
mod pieces;
mod place;
mod portrait;
mod syncing;

pub use about::{About, MAX_REACTION};
pub use account_parts::{
    AccountPart, Joining, MAX_ACCOUNT_PART, MAX_ACCOUNT_PARTS, MAX_JOINED, MAX_JOINED_CONTACT,
    split,
};
pub use bytes::{FormatError, Reader, Writer};
pub use chain::{Chain, FIRST, LABEL, unpadded};
pub use devices::{Between, MAX_CONTACT_ACCOUNT, MAX_HOPS};
pub use envelope::{Address, Envelope, MAX_ENVELOPE};
pub use event::{
    Body, Event, EventId, MAX_INVITE, MAX_NAME, MAX_PARTS, MAX_PIECE, MAX_TEXT, Media,
};
pub use life::Life;
pub use lists::{Known, Lists};
pub use place::{Place, Position};
pub use portrait::MAX_PORTRAIT;
pub use syncing::{MAX_READ, MAX_VERSION, Setting};
