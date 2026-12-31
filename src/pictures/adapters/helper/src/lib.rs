// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Decodes pictures in a separate program, so that a dangerous picture finds no keys and no chats. See ADR-0041.

use alkanet_pictures_core::{Answer, Job, Pixels, Trouble};
use std::ffi::OsStr;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(target_os = "linux")]
mod linux;
mod locked;
#[cfg(target_os = "macos")]
mod macos;

pub use locked::{Kind, START, lock, locked_or_refused};

/// How often the app looks at the memory of the program while it waits.
const LOOK: Duration = Duration::from_millis(5);

/// How the app starts the program for one kind of job. Tests use it too, so they prove the real way in.
///
/// On macOS the program starts inside a sandbox (ADR-0058): `sandbox-exec` starts it. Elsewhere it starts as it is.
///
/// # Errors
/// If the program cannot be started inside its sandbox. Then it must not be started at all.
pub fn command(
    program: &Path,
    arguments: impl IntoIterator<Item = impl AsRef<OsStr>>,
    kind: Kind,
) -> std::io::Result<Command> {
    #[cfg(target_os = "macos")]
    let mut command = {
        let (sandbox, start) = macos::sandboxed(program)?;
        let mut command = Command::new(sandbox);
        command.args(start);
        command
    };
    #[cfg(not(target_os = "macos"))]
    let mut command = Command::new(program);
    command.args(arguments).arg(kind.argument());
    Ok(command)
}

/// The program that decodes. It is started once for each picture.
#[derive(Clone, Debug)]
pub struct Helper {
    program: PathBuf,
    arguments: Vec<OsString>,
    patience: Duration,
}

impl Helper {
    /// This very program, started again with one argument. Apps use nothing else (ADR-0029).
    ///
    /// # Errors
    /// If the system does not say where this program is.
    pub fn own(argument: &str, patience: Duration) -> std::io::Result<Self> {
        let this = std::env::current_exe()?;
        Ok(Self::new(this, [argument.into()], patience))
    }

    /// Another program, for tests. `patience` is how long one picture may take.
    #[must_use]
    pub fn new(
        program: PathBuf,
        arguments: impl IntoIterator<Item = OsString>,
        patience: Duration,
    ) -> Self {
        let arguments = arguments.into_iter().collect();
        Self {
            program,
            arguments,
            patience,
        }
    }

    /// Encodes a file of our own again, so that only the visible picture is left.
    ///
    /// # Errors
    /// If it is no picture, or cannot be used.
    pub fn clean(&self, file: Vec<u8>, most: u32) -> Result<Vec<u8>, Trouble> {
        match self.ask(Job::Clean { most }, file)? {
            Answer::Cleaned(picture) => Ok(picture),
            Answer::Shown(_) | Answer::Refused(_) => Err(Trouble::Broken),
        }
    }

    /// Decodes a picture from a chat.
    ///
    /// # Errors
    /// If it is not exactly what our own app sends.
    pub fn show(&self, picture: Vec<u8>, longest: u32) -> Result<Pixels, Trouble> {
        match self.ask(Job::Show { longest }, picture)? {
            Answer::Shown(pixels) => Ok(pixels),
            Answer::Cleaned(_) | Answer::Refused(_) => Err(Trouble::Broken),
        }
    }

    fn ask(&self, job: Job, picture: Vec<u8>) -> Result<Answer, Trouble> {
        let kind = Kind::of(job);
        let mut running = self.start(kind).ok_or(Trouble::Missing)?;
        let (mut input, output) = running.pipes().ok_or(Trouble::Missing)?;
        thread::spawn(move || {
            // The program may refuse before it has read everything.
            let _ = input
                .write_all(&job.to_bytes())
                .and_then(|()| input.write_all(&picture));
        });
        let (tell, told) = mpsc::channel();
        thread::spawn(move || {
            let mut answer = Vec::new();
            let read = output
                .take(job.longest_answer() + 1)
                .read_to_end(&mut answer);
            let _ = tell.send(read.map(|_| answer));
        });
        let answer = running.wait(&told, self.patience, kind)?;
        job.check(&answer.map_err(|_| Trouble::Broken)?)
    }

    fn start(&self, kind: Kind) -> Option<Running> {
        let mut command = command(&self.program, &self.arguments, kind).ok()?;
        // Settings of the system can hold secrets of other programs.
        command
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        without_window(&mut command);
        command.spawn().ok().map(Running)
    }
}

/// Stops the program when we do not wait for it any more, whatever it is doing.
struct Running(Child);

impl Running {
    /// Waits for the answer until patience runs out, or until the program takes more memory than its job may.
    fn wait<T>(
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
        macos::footprint(self.0.id()).is_some_and(|used| used > kind.limit())
    }

    #[cfg(not(target_os = "macos"))]
    #[allow(
        clippy::unused_self,
        reason = "the system limits the memory, see ADR-0055"
    )]
    const fn too_big(&self, _: Kind) -> bool {
        false
    }

    fn pipes(&mut self) -> Option<(impl Write + use<>, impl Read + use<>)> {
        Some((self.0.stdin.take()?, self.0.stdout.take()?))
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[cfg(windows)]
fn without_window(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
const fn without_window(_: &mut Command) {}
