// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Starts the program that decodes pictures inside a job and an `AppContainer` with no capabilities, on Windows, and
//! lets that program check that it is inside. The only crate with `unsafe` code, and only for these system calls;
//! its interface is safe. On other systems it is empty. See ADR-0057.

#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub use windows::{Caged, check, start};
