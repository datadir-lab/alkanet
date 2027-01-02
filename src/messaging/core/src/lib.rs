// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! One-to-one chats. See the slice's README for how an app drives this.

#![no_std]

extern crate alloc;

mod answers;
mod attachments;
mod between;
mod calling;
mod chained;
mod chains;
mod checking;
mod client;
mod contact;
mod copies;
mod devices;
mod fading;
mod forwarding;
mod habits;
mod introducing;
mod inviting;
mod joining;
mod labels;
mod listing;
mod lists;
mod mailbox;
mod meeting;
mod names;
mod noted;
mod notes;
mod obstacle;
mod once;
mod pieces;
mod portraits;
mod profile;
mod public;
mod reactions;
mod reading;
mod receipts;
mod receive;
mod records;
mod restoring;
mod saving;
mod searching;
mod sending;
mod syncing;
mod telling;
#[cfg(feature = "test-bed-devices")]
mod test_bed;
mod unpacking;
mod unsent;
mod updates;
mod updating;
mod versions;
mod waking;
mod who;
mod work;

pub use attachments::{Attachment, MAX_ATTACHMENT};
pub use calling::Phase;
pub use checking::{Check, Compared, SCAN_MARKER, Way, judge, scan_text};
pub use client::{Client, CommandError};
pub use contact::{Contact, Message, State, UpdateChoice};
pub use fading::Wishes;
pub use forwarding::{MAX_FORWARDS, Origin};
pub use habits::{Habits, Pause};
pub use introducing::Suggestion;
pub use inviting::{Names, OpenInvite};
pub use labels::{Label, Labels};
pub use lists::{Change, Line, SHOW_AGAIN_AFTER};
pub use names::Doubt;
pub use noted::Notes;
pub use notes::CHANGEABLE;
pub use obstacle::Obstacle;
pub use pieces::Reading;
pub use portraits::Given;
pub use profile::Profile;
pub use public::OpenAddress;
pub use records::{Changes, NotSaved, Place, Records, Store};
pub use restoring::Damaged;
pub use searching::{Searched, Trouble};
pub use updates::{MAX_CHOSEN, UPDATE_LIFE};
pub use updating::Update;
pub use who::Standing;
pub use work::Request;
