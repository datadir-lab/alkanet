// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Runs all test programs, several at a time, and says how long they took. Cargo runs one after the other.
//! The push hook runs only the tests that always run (ADR-0074).

use super::Outcome;
use super::affected::Affected;
use super::running::{self, Ended};
use super::workers;
use std::collections::VecDeque;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

const BUILD: &[&str] = &[
    "test",
    "--locked",
    "--no-run",
    "--message-format=json-render-diagnostics",
];
/// All crates, or in the push hook only those whose tests always run: `tests/architecture` and `xtask`.
const EVERY_CRATE: &[&str] = &["--workspace"];
const ALWAYS_RUN: &[&str] = &["--package", "architecture-tests", "--package", "xtask"];
const EXAMPLES: &[&str] = &[
    "cargo",
    "test",
    "--workspace",
    "--locked",
    "--quiet",
    "--doc",
];
/// How many of the slowest programs are named.
const NAMED: usize = 8;
/// A test program that runs longer is stopped and named (ADR-0060). Above the five minutes of a whole gate
/// (ADR-0033), so that a slow but healthy computer passes, and below the 15 minutes after which CI stops the
/// job without saying which test hung.
const LIMIT: Duration = Duration::from_mins(6);

#[derive(Clone, Debug, PartialEq, Eq)]
struct Program {
    path: PathBuf,
    /// Tests expect to run in the folder of their crate.
    folder: PathBuf,
}

struct Finished {
    name: String,
    took: Duration,
    outcome: Outcome,
}

/// With `quick`, only the tests that always run, without the examples in documentation.
pub fn run(affected: &Affected, in_ci: bool, quick: bool) -> Outcome {
    let mut compile = Command::new("cargo");
    compile
        .args(BUILD)
        .args(if quick { ALWAYS_RUN } else { EVERY_CRATE });
    workers::limit_cargo(&mut compile, in_ci);
    let built = match compile.output() {
        Ok(built) if built.status.success() => built,
        Ok(built) => return Outcome::Failed(super::text(&built)),
        Err(error) => return Outcome::Failed(format!("cannot run cargo: {error}")),
    };
    super::progress(in_ci, "The test programs are built");
    let mut programs = listed(&String::from_utf8_lossy(&built.stdout));
    let all = programs.len();
    programs.retain(|program| affected.includes(&program.folder));
    if programs.is_empty() {
        return Outcome::Failed("cargo listed no test programs".to_owned());
    }
    let mut finished = run_all(programs, in_ci);
    finished.sort_by_key(|program| std::cmp::Reverse(program.took));
    let times = times(&finished, all);
    let failed: Vec<_> = finished
        .iter()
        .filter_map(|program| match &program.outcome {
            Outcome::Failed(output) => Some(output.as_str()),
            _ => None,
        })
        .collect();
    if !failed.is_empty() {
        return Outcome::Failed(format!("{}\n{times}", failed.join("\n")));
    }
    if quick {
        return Outcome::Passed(times);
    }
    match super::run_command(EXAMPLES, in_ci) {
        Outcome::Passed(_) => Outcome::Passed(times),
        other => other,
    }
}

/// The test programs in the messages of Cargo. Whole conversations come first, because they take longest.
fn listed(messages: &str) -> Vec<Program> {
    let tests = messages.lines().filter(|line| is_test(line));
    let program = |line: &str| {
        let path = PathBuf::from(value(line, "executable")?);
        let manifest = PathBuf::from(value(line, "manifest_path")?);
        let folder = manifest.parent()?.to_owned();
        Some(Program { path, folder })
    };
    let mut programs: Vec<_> = tests.filter_map(program).collect();
    programs.sort_by_key(|program| {
        !program
            .folder
            .components()
            .any(|part| part.as_os_str() == "tests")
    });
    programs
}

/// Whether this was built as a test. The app itself is listed too, and must not be started.
fn is_test(line: &str) -> bool {
    let profile = line.split_once("\"profile\":{").map(|(_, rest)| rest);
    let profile = profile.and_then(|rest| rest.split_once('}'));
    profile.is_some_and(|(profile, _)| profile.contains("\"test\":true"))
}

/// The text with this key in a line of JSON. Cargo escapes nothing but backslashes in paths.
fn value(line: &str, key: &str) -> Option<String> {
    let (_, rest) = line.split_once(&format!("\"{key}\":\""))?;
    let (value, _) = rest.split_once('"')?;
    Some(value.replace("\\\\", "\\"))
}

fn run_all(programs: Vec<Program>, in_ci: bool) -> Vec<Finished> {
    let cores = thread::available_parallelism().map_or(2, usize::from);
    let waiting = Mutex::new(VecDeque::from(programs));
    let next = || waiting.lock().ok()?.pop_front();
    let worker = || {
        std::iter::from_fn(next)
            .map(|program| run_one(&program, in_ci, LIMIT))
            .collect::<Vec<_>>()
    };
    thread::scope(|scope| {
        let workers: Vec<_> = (0..workers::test_programs(in_ci, cores))
            .map(|_| scope.spawn(worker))
            .collect();
        let crashed = |_| {
            let outcome = Outcome::Failed("running the tests crashed".to_owned());
            let (name, took) = ("unknown".to_owned(), Duration::ZERO);
            vec![Finished {
                name,
                took,
                outcome,
            }]
        };
        let finished = workers
            .into_iter()
            .map(|worker| worker.join().unwrap_or_else(crashed));
        finished.flatten().collect()
    })
}

fn run_one(program: &Program, in_ci: bool, limit: Duration) -> Finished {
    let mut command = Command::new(&program.path);
    command.arg("--quiet").current_dir(&program.folder);
    workers::limit_tests(&mut command, in_ci);
    judged(name(&program.path), command, in_ci, limit)
}

/// Runs a test program, stops it at the limit, and says how it ended.
fn judged(name: String, command: Command, in_ci: bool, limit: Duration) -> Finished {
    let start = Instant::now();
    super::progress(in_ci, &format!("{name} starts"));
    let seconds = limit.as_secs();
    let (outcome, news) = match running::run(command, limit) {
        Ok(Ended::Passed) => (Outcome::Passed(String::new()), None),
        Ok(Ended::Failed(output)) => (Outcome::Failed(format!("> {name}\n{output}")), None),
        Ok(Ended::Hung(output)) => {
            let hung = format!("{name} stopped after {seconds} s: it hung");
            (Outcome::Failed(format!("> {hung}\n{output}")), Some(hung))
        }
        Err(error) => (Outcome::Failed(format!("cannot run {name}: {error}")), None),
    };
    let took = start.elapsed();
    let news = news.unwrap_or_else(|| format!("{name} ended after {} s", took.as_secs()));
    super::progress(in_ci, &news);
    Finished {
        name,
        took,
        outcome,
    }
}

/// Without the number that Cargo adds.
fn name(path: &Path) -> String {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let name = stem.rsplit_once('-').map_or(&*stem, |(name, _)| name);
    name.to_owned()
}

fn times(finished: &[Finished], all: usize) -> String {
    let mut times = format!(
        "{} of {all} test programs ran. The slowest:\n",
        finished.len()
    );
    for program in finished.iter().take(NAMED) {
        let _ = writeln!(
            times,
            "{:>5.1} s  {}",
            program.took.as_secs_f32(),
            program.name
        );
    }
    times
}

#[cfg(test)]
mod tests {
    use super::super::running::tests::{SLOW, fake};
    use super::{Outcome, Program, judged, listed, name};
    use std::path::Path;
    use std::time::Duration;

    const LIMIT: Duration = Duration::from_secs(2);

    #[test]
    fn a_hung_program_is_stopped_and_named() {
        let finished = judged("fake".to_owned(), fake(true), false, LIMIT);
        assert!(finished.took < LIMIT * 5, "it was stopped in time");
        let Outcome::Failed(text) = finished.outcome else {
            panic!("a hung program fails");
        };
        assert!(
            text.starts_with("> fake stopped after 2 s: it hung"),
            "{text}"
        );
    }

    #[test]
    fn what_a_hung_program_printed_is_kept() {
        let finished = judged("fake".to_owned(), fake(true), false, LIMIT);
        assert!(matches!(&finished.outcome, Outcome::Failed(text) if text.contains(SLOW)));
        let passed = judged("fake".to_owned(), fake(false), false, LIMIT);
        assert_eq!(
            passed.outcome,
            Outcome::Passed(String::new()),
            "passed ones stay quiet"
        );
    }

    const MESSAGES: &str = r#"
{"reason":"compiler-artifact","manifest_path":"C:\\a\\src\\x\\Cargo.toml","profile":{"test":true},"executable":"C:\\a\\target\\x-12ab.exe"}
{"reason":"compiler-artifact","manifest_path":"/a/src/y/Cargo.toml","target":{"kind":["bin"],"test":true},"profile":{"test":false},"executable":"/a/target/y"}
{"reason":"compiler-artifact","manifest_path":"/a/src/z/Cargo.toml","profile":{"test":true},"executable":null}
{"reason":"compiler-artifact","manifest_path":"/a/tests/e2e/Cargo.toml","profile":{"test":true},"executable":"/a/target/talk-34cd"}
{"reason":"build-finished","success":true}"#;

    #[test]
    fn finds_every_test_program_and_starts_with_conversations() {
        let programs = listed(MESSAGES);
        let expected = Program {
            path: "/a/target/talk-34cd".into(),
            folder: "/a/tests/e2e".into(),
        };
        assert_eq!(programs[0], expected);
        assert_eq!(programs.len(), 2);
        assert_eq!(programs[1].path, Path::new("C:\\a\\target\\x-12ab.exe"));
    }

    #[test]
    fn names_have_no_number() {
        assert_eq!(name(Path::new("/a/target/talk-34cd")), "talk");
    }
}
