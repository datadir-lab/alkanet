// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Voice calls between two contacts, see ADR-0062. Only a contact who is allowed to can ring, ringing sends
//! nothing back, and every frame has one size and leaves at one pace, also in silence. No I/O, no clock and no
//! randomness: the app passes them in (ADR-0011).

#![no_std]

extern crate alloc;

mod call;
mod frames;
mod signals;
#[cfg(test)]
mod tests;

pub use call::{Caller, Calling, Ringing, Running, admit};
pub use frames::{FRAME, FRAME_MS, FrameReceiver, FrameSender, Pacer, Refused, WIRE_FRAME};
pub use signals::{CallId, MEETING_TOKEN, Signal, SignalError};

/// How long a call may ring without an answer: 5 minutes, because a quiet mailbox is looked into only every 2 to 4
/// minutes (ADR-0057). The relay forgets the meeting token after this time too.
pub const RING_MS: u64 = 300_000;
