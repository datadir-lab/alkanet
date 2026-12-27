// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Our own Tor program: started when it is needed first, and stopped with us.

use std::io::{self, BufRead, BufReader, ErrorKind};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::Duration;

/// Tor opens its port before it connects to anything, so this is quick.
const START: Duration = Duration::from_secs(30);
const PORT_LINE: &str = "Opened Socks listener connection (ready) on 127.0.0.1:";

/// What we need to know to start it.
pub struct Own {
    /// The folder with the program.
    pub folder: PathBuf,
    /// Where Tor keeps what it knows about the network. It creates this folder.
    pub data: PathBuf,
    /// Whether the folder holds exactly what [`crate::pinned`] lists. Asked before each start.
    pub is_genuine: Box<dyn Fn(&Path) -> bool + Send + Sync>,
    /// More options, for tests on a private network. Apps give none.
    pub more: Vec<(String, String)>,
}

struct Running {
    child: Child,
    port: u16,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub struct Launcher {
    own: Own,
    running: Mutex<Option<Running>>,
}

impl Launcher {
    pub const fn new(own: Own) -> Self {
        Self {
            own,
            running: Mutex::new(None),
        }
    }

    /// The port of the program, which is started if it does not run.
    pub fn port(&self) -> io::Result<u16> {
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(program) = running.as_mut()
            && matches!(program.child.try_wait(), Ok(None))
        {
            return Ok(program.port);
        }
        // The old one has to be gone first, because it locks its folder.
        *running = None;
        let started = self.start()?;
        let port = started.port;
        *running = Some(started);
        Ok(port)
    }

    pub fn process(&self) -> Option<u32> {
        let running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        running.as_ref().map(|program| program.child.id())
    }

    fn start(&self) -> io::Result<Running> {
        if !(self.own.is_genuine)(&self.own.folder) {
            let changed = "the Tor program is not the one that belongs to this app";
            return Err(io::Error::new(ErrorKind::PermissionDenied, changed));
        }
        let mut child = self.command().spawn()?;
        let output = child.stdout.take().ok_or(ErrorKind::BrokenPipe)?;
        // From here on, leaving this function stops the program.
        let mut running = Running { child, port: 0 };
        running.port = wait_for_port(&read_ports(output))?;
        Ok(running)
    }

    /// All settings are arguments. Tor reads no file with settings, also not one of the system.
    fn command(&self) -> Command {
        let folder = &self.own.folder;
        let none = self.own.data.join("no-settings");
        let mut command = Command::new(folder.join(crate::pins::program()));
        command.arg("-f").arg(&none).arg("--ignore-missing-torrc");
        command.arg("--defaults-torrc").arg(&none);
        command.arg("--DataDirectory").arg(&self.own.data);
        let owner = std::process::id().to_string();
        for (name, value) in [
            ("SocksPort", "127.0.0.1:auto OnionTrafficOnly"),
            ("ClientOnly", "1"),
            ("NoExec", "1"),
            ("Log", "notice stdout"),
            // If we crash, Tor notices it and stops.
            ("__OwningControllerProcess", owner.as_str()),
        ] {
            command.arg(format!("--{name}")).arg(value);
        }
        for (name, value) in &self.own.more {
            command.arg(format!("--{name}")).arg(value);
        }
        // On Linux, the libraries beside the program are found only this way.
        command.env("LD_LIBRARY_PATH", folder);
        command.stdin(Stdio::null()).stdout(Stdio::piped());
        command.stderr(Stdio::null());
        without_window(&mut command);
        command
    }
}

/// Otherwise Windows opens a black window next to the app.
#[cfg(windows)]
fn without_window(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
const fn without_window(_: &mut Command) {}

/// Reads everything that Tor says until it ends, because it would stop if nobody did. Keeps only the port.
fn read_ports(output: impl io::Read + Send + 'static) -> Receiver<u16> {
    let (sender, ports) = channel();
    thread::spawn(move || {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            if let Some(port) = port_in(&line) {
                let _ = sender.send(port);
            }
        }
    });
    ports
}

fn wait_for_port(ports: &Receiver<u16>) -> io::Result<u16> {
    ports
        .recv_timeout(START)
        .map_err(|_| io::Error::new(ErrorKind::NotConnected, "Tor did not start"))
}

fn port_in(line: &str) -> Option<u16> {
    line.split_once(PORT_LINE)?.1.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::port_in;

    #[test]
    fn finds_the_port_in_what_tor_says() {
        let line = "Dec 27 03:06:47.686 [notice] Opened Socks listener connection (ready) on 127.0.0.1:27500";
        assert_eq!(port_in(line), Some(27500));
        for other in ["", "[notice] Opening Socks listener on 127.0.0.1:0"] {
            assert_eq!(port_in(other), None);
        }
    }
}
