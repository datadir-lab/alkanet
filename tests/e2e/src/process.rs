// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Real programs, started for a test and stopped after it.

use alkanet_messaging_core::longest_pause;
use alkanet_routes_core::Mode;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::OnceLock;
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};

/// Usual real time after which waiting for a line counts as a failure.
const PATIENCE: Duration = Duration::from_secs(30);

/// How long a client may take to see an envelope that lands in one of its mailboxes after a quiet time: the look
/// that finds it leaves at the latest after the longest pause of ADR-0057, and its answer then comes within the
/// usual patience. A receipt that rides with a reply lands in the mailbox of the author, which may have been quiet.
#[must_use]
pub fn after_a_quiet_time(mode: Mode) -> Duration {
    Duration::from_millis(longest_pause(mode)) + PATIENCE
}

pub struct Program {
    child: Child,
    input: ChildStdin,
    lines: Receiver<String>,
    seen: Vec<String>,
    patience: Duration,
}

impl Program {
    /// Starts one of our programs. Builds it first if necessary.
    ///
    /// # Panics
    /// If it does not build or start.
    #[must_use]
    pub fn start(name: &str, arguments: &[&str]) -> Self {
        Self::start_with(name, arguments, &[])
    }

    /// Like [`Program::start`], with variables in its environment.
    ///
    /// # Panics
    /// If it does not build or start.
    #[must_use]
    pub fn start_with(name: &str, arguments: &[&str], variables: &[(&str, &str)]) -> Self {
        let named = |path: &&PathBuf| path.file_stem().is_some_and(|stem| stem == name);
        let path = programs().iter().find(named);
        let mut command = Command::new(path.expect("the program was built"));
        command.args(arguments).envs(variables.iter().copied());
        Self::run(command)
    }

    /// Starts any program.
    ///
    /// # Panics
    /// If it does not start.
    #[must_use]
    pub fn run(mut command: Command) -> Self {
        command.stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut child = command.spawn().expect("the program starts");
        let input = child.stdin.take().expect("input is piped");
        let output = child.stdout.take().expect("output is piped");
        let (sender, lines) = channel();
        thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if sender.send(line).is_err() {
                    return;
                }
            }
        });
        Self {
            child,
            input,
            lines,
            seen: Vec::new(),
            patience: PATIENCE,
        }
    }

    /// The number that the system gave it.
    #[must_use]
    pub fn id(&self) -> u32 {
        self.child.id()
    }

    /// For programs that need more time than usual.
    pub const fn set_patience(&mut self, patience: Duration) {
        self.patience = patience;
    }

    /// # Panics
    /// If the program has stopped.
    pub fn type_line(&mut self, line: &str) {
        writeln!(self.input, "{line}").expect("the program is running");
    }

    /// Waits for a line that starts with `start`, and returns the rest of it.
    ///
    /// # Panics
    /// If there is none in time. Prints what the program said instead.
    pub fn wait_for(&mut self, start: &str) -> String {
        let line = self.wait(self.patience, start, |line| line.starts_with(start));
        line[start.len()..].to_owned()
    }

    /// Like [`Program::wait_for`], with its own limit.
    ///
    /// # Panics
    /// If there is none in time. Prints what the program said instead.
    pub fn wait_for_within(&mut self, limit: Duration, start: &str) -> String {
        let line = self.wait(limit, start, |line| line.starts_with(start));
        line[start.len()..].to_owned()
    }

    /// Waits for lines that start with each of `starts`, in any order, because the envelopes that bring them may
    /// overtake each other. Returns the rest of each line, in the order of `starts`.
    ///
    /// # Panics
    /// If one is missing in time. Prints what the program said instead.
    pub fn wait_for_each(&mut self, starts: &[&str]) -> Vec<String> {
        let mut found: Vec<Option<String>> = vec![None; starts.len()];
        let end = Instant::now() + self.patience;
        while let Some(missing) = found.iter().position(Option::is_none) {
            let left = end.saturating_duration_since(Instant::now());
            let wanted = |line: &str| {
                let open = starts.iter().zip(&found).filter(|(_, seen)| seen.is_none());
                open.map(|(start, _)| start)
                    .any(|start| line.starts_with(start))
            };
            let line = self.wait(left, starts[missing], wanted);
            let open = starts
                .iter()
                .zip(&found)
                .position(|(start, seen)| seen.is_none() && line.starts_with(start));
            let index = open.expect("the line was wanted");
            found[index] = Some(line[starts[index].len()..].to_owned());
        }
        found.into_iter().flatten().collect()
    }

    /// Everything that it said so far and no wait wanted, for the message of a failure.
    pub fn said(&mut self) -> String {
        self.seen.extend(self.lines.try_iter());
        self.seen.join("\n  ")
    }

    /// Waits for a certain line.
    ///
    /// # Panics
    /// If there is none within the limit. Prints what the program said instead.
    pub fn wait_until(&mut self, limit: Duration, wanted: impl Fn(&str) -> bool) -> String {
        self.wait(limit, "the wanted text", wanted)
    }

    fn wait(&mut self, limit: Duration, what: &str, wanted: impl Fn(&str) -> bool) -> String {
        let end = Instant::now() + limit;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            let Ok(line) = self.lines.recv_timeout(left) else {
                let said = self.seen.join("\n  ");
                panic!("no line has `{what}`. It said:\n  {said}");
            };
            if wanted(&line) {
                return line;
            }
            self.seen.push(line);
        }
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Our programs, built with the same settings as this test. Cargo says where they are.
fn programs() -> &'static [PathBuf] {
    static PROGRAMS: OnceLock<Vec<PathBuf>> = OnceLock::new();
    PROGRAMS.get_or_init(|| {
        let mut build = Command::new(env!("CARGO"));
        build.args(["build", "--locked", "--bins", "--message-format"]);
        build.arg("json-render-diagnostics");
        build.args(["--package", "alkanet-apps-relay"]);
        build.args(["--package", "alkanet-apps-cli"]);
        build.current_dir(env!("CARGO_MANIFEST_DIR"));
        if !cfg!(debug_assertions) {
            build.arg("--release");
        }
        let output = build.stderr(Stdio::inherit()).output().expect("cargo runs");
        assert!(output.status.success(), "the programs build");
        let messages = String::from_utf8_lossy(&output.stdout);
        messages.lines().filter_map(executable).collect()
    })
}

/// The path in a message from cargo, which is a line of JSON.
fn executable(message: &str) -> Option<PathBuf> {
    let (_, rest) = message.split_once("\"executable\":\"")?;
    let (path, _) = rest.split_once('"')?;
    Some(path.replace("\\\\", "\\").into())
}

#[cfg(test)]
mod tests {
    use super::executable;

    #[test]
    fn finds_programs_in_messages_from_cargo() {
        let found =
            executable(r#"{"filenames":["a"],"executable":"D:\\x\\relay.exe","fresh":true}"#);
        assert_eq!(found.unwrap().to_str(), Some(r"D:\x\relay.exe"));
        assert_eq!(executable(r#"{"executable":null,"fresh":true}"#), None);
    }
}
