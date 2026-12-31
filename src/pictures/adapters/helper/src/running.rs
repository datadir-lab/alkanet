// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Starts the program that decodes, in the same way on every system. See ADR-0041, ADR-0055 and ADR-0057.

use crate::Kind;
use std::ffi::OsString;
use std::io::{self, PipeReader, PipeWriter};
use std::path::Path;

/// A program that decodes one picture. It is stopped when this is dropped, whatever it is doing.
pub struct Running {
    #[cfg(windows)]
    caged: alkanet_pictures_cage::Caged,
    #[cfg(not(windows))]
    child: std::process::Child,
    input: Option<PipeWriter>,
    output: Option<PipeReader>,
}

impl Running {
    /// What the program reads, and what it answers. Only once.
    pub fn pipes(&mut self) -> Option<(PipeWriter, PipeReader)> {
        Some((self.input.take()?, self.output.take()?))
    }

    /// The most memory that the program has committed so far, as its job counts it.
    ///
    /// # Errors
    /// If the system does not tell.
    #[cfg(windows)]
    pub fn peak_memory(&self) -> io::Result<u64> {
        self.caged.peak_memory()
    }
}

#[cfg(not(windows))]
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Starts `program` with `arguments` and the argument of `kind`, without the settings of the app (on Windows only
/// where the system folders are), and its errors going nowhere. The app and the tests use only this.
///
/// On Windows, the program starts inside a job that limits its memory to what `kind` needs, and in an
/// `AppContainer` with no capabilities. On Linux, it locks itself in (`lock`).
///
/// # Errors
/// If the program cannot be started, or on Windows, if any part of the lock cannot be set up.
pub fn start(program: &Path, arguments: &[OsString], kind: Kind) -> io::Result<Running> {
    let mut arguments = arguments.to_vec();
    arguments.push(kind.argument().into());
    started(program, &arguments, kind)
}

#[cfg(windows)]
fn started(program: &Path, arguments: &[OsString], kind: Kind) -> io::Result<Running> {
    let mut caged = alkanet_pictures_cage::start(program, arguments, kind.limit())?;
    let (input, output) = caged.pipes().ok_or_else(|| io::Error::other("no pipes"))?;
    Ok(Running {
        caged,
        input: Some(input),
        output: Some(output),
    })
}

#[cfg(not(windows))]
fn started(program: &Path, arguments: &[OsString], _: Kind) -> io::Result<Running> {
    use std::process::{Command, Stdio};
    let (child_input, input) = io::pipe()?;
    let (output, child_output) = io::pipe()?;
    // Settings of the system can hold secrets of other programs.
    let child = Command::new(program)
        .args(arguments)
        .env_clear()
        .stdin(child_input)
        .stdout(child_output)
        .stderr(Stdio::null())
        .spawn()?;
    Ok(Running {
        child,
        input: Some(input),
        output: Some(output),
    })
}
