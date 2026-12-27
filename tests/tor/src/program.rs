// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The official Tor program: where it is, and how it starts.

use e2e_tests::process::Program;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Starts Tor with these settings. It stops when this process does.
///
/// # Panics
/// If it does not start.
#[must_use]
pub fn run(tor: &Path, settings: &Path) -> Program {
    let mut command = command(tor, settings);
    let owner = std::process::id().to_string();
    command.args(["--__OwningControllerProcess", &owner]);
    Program::run(command)
}

pub(crate) fn command(tor: &Path, settings: &Path) -> Command {
    let mut command = Command::new(tor);
    command.arg("-f").arg(settings);
    // On Linux, the libraries beside the program are found only this way.
    command.env("LD_LIBRARY_PATH", tor.parent().expect("it is in a folder"));
    command
}

/// Asks the xtask for the pinned program, which downloads it the first time.
pub(crate) fn fetch(root: &Path) -> PathBuf {
    let mut command = Command::new(env!("CARGO"));
    command.args([
        "run",
        "--quiet",
        "--locked",
        "--package",
        "xtask",
        "--",
        "tor",
    ]);
    let output = command.current_dir(root).output().expect("cargo runs");
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "`cargo xtask tor` failed: {said}");
    plain(String::from_utf8_lossy(&output.stdout).trim().into())
}

/// Tor does not know the longer form that Windows has for paths.
pub(crate) fn plain(path: PathBuf) -> PathBuf {
    let short = path.to_str().and_then(|path| path.strip_prefix(r"\\?\"));
    short.map(PathBuf::from).unwrap_or(path)
}
