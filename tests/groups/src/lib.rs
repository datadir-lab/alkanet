// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The exam for group membership: who can add, remove, promote and demote, and what happens when changes
//! cross during a split. See `docs/specs/2026-12-31-group-membership-rules.md`.

pub mod candidate;
mod change;
mod codec;
mod device;
pub mod exam;
mod graph;
mod last_wins;
pub mod model;
pub mod people;
mod reference;
pub mod rules;
pub mod scenarios;
mod wire;
pub mod world;

pub use change::Action;
