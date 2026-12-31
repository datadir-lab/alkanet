// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A private Tor network on this computer, made of the official Tor program. See ADR-0028.

mod authority;
mod config;
pub mod connections;
pub mod control;
pub mod network;
pub mod program;
pub mod service;
pub mod suite;

use std::time::Duration;

/// The authorities agree every 20 seconds. A busy computer can miss a few rounds.
pub const PATIENCE: Duration = Duration::from_secs(180);
