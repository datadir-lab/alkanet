// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Rules for commits and pull requests.

mod attribution;
pub mod commit;
pub mod guard;
pub mod history;
pub mod issues;
pub mod pull_request;
mod signoff;
#[cfg(test)]
mod vectors;

/// Reads an environment variable that the workflow sets.
fn variable(name: &str) -> Result<String, String> {
    std::env::var(name).map_err(|error| format!("{name}: {error}"))
}
