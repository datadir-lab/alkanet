//! Rules for commits and pull requests.

mod attribution;
pub mod commit;
pub mod guard;
pub mod issues;
pub mod pull_request;

/// Reads an environment variable that the workflow sets.
fn variable(name: &str) -> Result<String, String> {
    std::env::var(name).map_err(|error| format!("{name}: {error}"))
}
