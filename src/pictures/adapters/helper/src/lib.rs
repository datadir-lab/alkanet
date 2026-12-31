// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Decodes pictures in a separate program, so that a dangerous picture finds no keys and no chats. See ADR-0041.

use alkanet_pictures_core::{Answer, Job, Pixels, Trouble};
use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

#[cfg(target_os = "linux")]
mod linux;
mod locked;

pub use locked::{Kind, START, lock, locked_or_refused};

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
        let mut running = self.start(Kind::of(job)).ok_or(Trouble::Missing)?;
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
        let answer = told.recv_timeout(self.patience);
        let answer = answer.map_err(|_| Trouble::Slow)?;
        job.check(&answer.map_err(|_| Trouble::Broken)?)
    }

    fn start(&self, kind: Kind) -> Option<Running> {
        let mut command = Command::new(&self.program);
        // Settings of the system can hold secrets of other programs.
        command
            .args(&self.arguments)
            .arg(kind.argument())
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
