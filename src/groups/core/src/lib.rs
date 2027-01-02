// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The rules of small groups, see ADR-0056: at most 20 members, one copy of each message for each member, a
//! member list that its owners sign and that every client checks and merges the same way, and a note when a
//! member sent different messages to different people. No I/O, no clock and no randomness: the app passes
//! them in (ADR-0011). Signatures go through `alkanet-crypto-core` (ADR-0016).

#![no_std]

extern crate alloc;

mod format;
mod history;
mod list;
mod members;
mod merging;
mod plans;
#[cfg(test)]
mod tests;

pub use format::{
    CONTEXT, FormatError, MAX_CHANGES, MAX_PARENTS, MAX_SIGNATURE, VERSION, decode_list,
    encode_list,
};
pub use history::{Diverged, History, Message, MessageId, Seen};
pub use list::{MemberList, Received};
pub use members::{
    Change, ChangeId, ChangeKey, Draft, GroupId, Kind, MAX_MEMBERS, MAX_SIGNERS, Role, Signature,
};
pub use merging::{Refused, State};
pub use plans::{FILE_SLOTS, FileKey, FileSlot, MessageCopy, file_plan, send_plan};
