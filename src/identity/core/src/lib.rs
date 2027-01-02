// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Who someone is: accounts with several devices, and invites or public addresses to write to us for the first time.

#![no_std]

extern crate alloc;

mod account;
mod card;
mod device;
mod invite;
mod meeting;
mod own;
mod phrase;
mod public;
mod saved;
mod statement;
mod text;
mod written;

pub use account::{Account, LIST_COUNTS_FOR, News, Refused};
pub use alkanet_envelope_core::Known;
pub use card::{CARD_COUNTS_FOR, Card, Shown};
pub use device::Device;
pub use invite::Invite;
pub use meeting::{Introduction, Meeting};
pub use own::{NotAdded, Own, RENEW_AFTER};
pub use phrase::{PHRASE_WORDS, Phrase, PhraseError};
pub use public::PublicAddress;
pub use saved::SavedAccount;
pub use statement::{DeviceList, Issue, MAX_DEVICES, MAX_TERMS, Named, Proof, Term};
pub use written::{ASKED, NotWritten};
