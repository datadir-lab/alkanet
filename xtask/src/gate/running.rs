// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Runs one program with a time limit, and keeps what it printed, also when it is stopped. See ADR-0060.

use std::io::{BufRead, BufReader, Read};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// How often we look whether the program has ended.
const LOOK: Duration = Duration::from_millis(100);
/// How long we wait for the rest of the output after the program has ended or was stopped.
const REST: Duration = Duration::from_secs(2);

/// How a program ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Ended {
    Passed,
    Failed(String),
    /// It ran longer than the limit and was stopped, with what it printed until then.
    Hung(String),
}

/// Runs the command until it ends or the limit is reached. Output goes into one text, line by line.
pub fn run(mut command: Command, limit: Duration) -> std::io::Result<Ended> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    own_group(&mut command);
    let mut child = command.spawn()?;
    let printed = Arc::new(Mutex::new(String::new()));
    let (done, finished) = mpsc::channel();
    let streams: [Option<Box<dyn Read + Send>>; 2] = [
        child.stdout.take().map(|out| Box::new(out) as _),
        child.stderr.take().map(|err| Box::new(err) as _),
    ];
    for stream in streams.into_iter().flatten() {
        keep(stream, Arc::clone(&printed), done.clone());
    }
    let ended = wait(&mut child, limit)?;
    // A child of the program can hold the pipes open, so we never wait for the readers for ever.
    let deadline = Instant::now() + REST;
    for _ in 0..2 {
        let left = deadline.saturating_duration_since(Instant::now());
        if finished.recv_timeout(left).is_err() {
            break;
        }
    }
    let printed = printed
        .lock()
        .map_or_else(|_| String::new(), |text| text.clone());
    Ok(match ended {
        Some(true) => Ended::Passed,
        Some(false) => Ended::Failed(printed),
        None => Ended::Hung(printed),
    })
}

/// Whether it succeeded, or `None` if it was stopped at the limit.
fn wait(child: &mut Child, limit: Duration) -> std::io::Result<Option<bool>> {
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status.success()));
        }
        if start.elapsed() >= limit {
            stop(child);
            return Ok(None);
        }
        thread::sleep(LOOK);
    }
}

/// Reads whole lines in a thread of its own, so that the order of stdout and stderr stays about right.
fn keep(stream: Box<dyn Read + Send>, printed: Arc<Mutex<String>>, done: Sender<()>) {
    thread::spawn(move || {
        let mut reader = BufReader::new(stream);
        let mut line = Vec::new();
        while reader
            .read_until(b'\n', &mut line)
            .is_ok_and(|read| read > 0)
        {
            if let Ok(mut printed) = printed.lock() {
                printed.push_str(&String::from_utf8_lossy(&line));
            }
            line.clear();
        }
        let _ = done.send(());
    });
}

/// The program and the programs it started, such as the helper that decodes pictures, get their own group.
#[cfg(unix)]
fn own_group(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    command.process_group(0);
}

/// Windows has no groups in the standard library. The helper that decodes pictures ends by itself when the
/// test program is gone, because its input then ends.
#[cfg(not(unix))]
fn own_group(_: &mut Command) {}

/// Stops the whole group. The standard library cannot send a signal to a group, but `kill` can.
fn stop(child: &mut Child) {
    #[cfg(unix)]
    {
        let group = format!("-{}", child.id());
        let _ = Command::new("kill")
            .args(["-KILL", "--", &group])
            .stderr(Stdio::null())
            .status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(test)]
pub mod tests {
    use std::process::Command;

    const HANG: &str = "ALKANET_GATE_FAKE_HANG";
    /// What libtest prints about a slow test.
    pub const SLOW: &str = "test chat::a_slow_wait has been running for over 60 seconds";

    /// This test program itself, as a test program that hangs, or one that passes at once.
    pub fn fake(hangs: bool) -> Command {
        let mut command = Command::new(std::env::current_exe().expect("tests know their program"));
        command.args([
            "--exact",
            "gate::running::tests::fake_test_program",
            "--nocapture",
            "--quiet",
        ]);
        if hangs {
            command.env(HANG, "1");
        }
        command
    }

    /// Does nothing, unless another test starts it to hang.
    #[test]
    fn fake_test_program() {
        if std::env::var_os(HANG).is_some() {
            println!("{SLOW}");
            loop {
                std::thread::park();
            }
        }
    }
}
