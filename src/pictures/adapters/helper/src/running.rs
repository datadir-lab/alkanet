// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Starts the program that decodes, in the same way on every system. See ADR-0041, ADR-0055, ADR-0061 and
//! ADR-0058.

use crate::Kind;
use alkanet_pictures_core::Trouble;
use std::ffi::OsString;
use std::io::{self, PipeReader, PipeWriter};
use std::path::Path;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

/// How often the app looks at the memory of the program while it waits.
const LOOK: Duration = Duration::from_millis(5);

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

    /// Waits for the answer until patience runs out, or until the program takes more memory than its job may.
    pub(crate) fn wait<T>(
        &self,
        told: &mpsc::Receiver<T>,
        patience: Duration,
        kind: Kind,
    ) -> Result<T, Trouble> {
        let end = Instant::now() + patience;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            match told.recv_timeout(left.min(LOOK)) {
                Ok(answer) => return Ok(answer),
                Err(RecvTimeoutError::Timeout) if self.too_big(kind) => {
                    return Err(Trouble::TooLarge);
                }
                Err(RecvTimeoutError::Timeout) if !left.is_zero() => {}
                Err(_) => return Err(Trouble::Slow),
            }
        }
    }

    /// macOS refuses a memory limit, so the app stops the program itself (ADR-0058). Elsewhere the system does.
    #[cfg(target_os = "macos")]
    fn too_big(&self, kind: Kind) -> bool {
        crate::macos::footprint(self.child.id()).is_some_and(|used| used > kind.limit())
    }

    #[cfg(not(target_os = "macos"))]
    #[allow(
        clippy::unused_self,
        reason = "the system limits the memory, see ADR-0055 and ADR-0061"
    )]
    const fn too_big(&self, _: Kind) -> bool {
        false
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
/// `AppContainer` with no capabilities. On macOS, it starts inside a sandbox, and the app watches its memory. On
/// Linux, it locks itself in (`lock`).
///
/// # Errors
/// If the program cannot be started, or if any part of its lock that the app sets up cannot be.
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
    use std::process::Stdio;
    let (child_input, input) = io::pipe()?;
    let (output, child_output) = io::pipe()?;
    // Settings of the system can hold secrets of other programs.
    let child = command(program)?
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

/// On macOS the program starts inside a sandbox (ADR-0058): `sandbox-exec` starts it.
#[cfg(target_os = "macos")]
fn command(program: &Path) -> io::Result<std::process::Command> {
    let (sandbox, start) = crate::macos::sandboxed(program)?;
    let mut command = std::process::Command::new(sandbox);
    command.args(start);
    Ok(command)
}

/// On Linux the program starts as it is, and locks itself in (ADR-0055).
#[cfg(not(any(target_os = "macos", windows)))]
#[allow(
    clippy::unnecessary_wraps,
    reason = "the same shape as on macOS, where it can fail"
)]
fn command(program: &Path) -> io::Result<std::process::Command> {
    Ok(std::process::Command::new(program))
}
