// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What a program that a picture took over can still do once it is locked in. See ADR-0055, ADR-0061 and
//! ADR-0058. This file is also that program.

#![cfg(any(target_os = "linux", target_os = "macos", windows))]

use alkanet_pictures_core::{Job, Trouble};
use alkanet_pictures_helper::{Helper, Kind, lock, locked_or_refused, start};
use std::ffi::OsString;
use std::fs::File;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// What the attack prints if it worked.
const ESCAPED: &str = "escaped";

/// On macOS, the system refuses a memory limit; the app watches the memory instead, see
/// `a_program_that_takes_too_much_memory_is_stopped`.
#[cfg(not(target_os = "macos"))]
const ATTACKS: &[&str] = &[
    "read_a_file",
    "create_a_file",
    "connect",
    "start_a_program",
    "take_memory",
];
#[cfg(target_os = "macos")]
const ATTACKS: &[&str] = &["read_a_file", "create_a_file", "connect", "start_a_program"];

/// How this program starts itself again for one test that is otherwise ignored.
fn only(test: &str) -> [&str; 4] {
    ["--exact", test, "--ignored", "--nocapture"]
}

/// What the attack is told through its input, because the lock passes it no settings of ours: one line each.
struct Question<'a> {
    attack: &'a str,
    locked: bool,
    port: u16,
    secret: &'a Path,
    new: &'a Path,
}

impl Question<'_> {
    fn to_text(&self) -> String {
        let locked = if self.locked { "yes" } else { "no" };
        let (secret, new) = (self.secret.display(), self.new.display());
        format!(
            "{}\n{locked}\n{}\n{secret}\n{new}\n",
            self.attack, self.port
        )
    }
}

/// Starts this program again with one attack, and says whether it worked. Locked in, it starts the way the app
/// starts the real program (`start`); otherwise with a plain `Command`, as any program.
fn escapes(question: &Question) -> bool {
    let program = std::env::current_exe().expect("this program has a path");
    let text = question.to_text();
    let answer = if question.locked {
        let arguments: Vec<OsString> = only("attacks").map(Into::into).to_vec();
        let mut running =
            start(&program, &arguments, Kind::Show).expect("ADR-0061: the lock starts");
        let (input, output) = running.pipes().expect("it has pipes");
        talk(input, output, &text)
    } else {
        let mut child = Command::new(program)
            .args(only("attacks"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("this program starts");
        let input = child.stdin.take().expect("it has an input");
        let output = child.stdout.take().expect("it has an output");
        let answer = talk(input, output, &text);
        let _ = child.wait();
        answer
    };
    answer.lines().any(|line| line == ESCAPED)
}

fn talk(mut input: impl Write, mut output: impl Read, question: &str) -> String {
    // A program that stops early does not read everything.
    let _ = input.write_all(question.as_bytes());
    drop(input);
    let mut answer = String::new();
    let _ = output.read_to_string(&mut answer);
    answer
}

/// A file of the person's, in their folder for temporary files, which the attack tries to read.
fn secret() -> PathBuf {
    let secret = std::env::temp_dir().join(format!("locked-in-secret-{}", std::process::id()));
    std::fs::write(&secret, "secret").expect("the test can write its own files");
    secret
}

/// What the sandbox refused lately, to see why a locked-in program stopped.
#[cfg(target_os = "macos")]
fn refused() -> String {
    let log = Command::new("/usr/bin/log")
        .args(["show", "--last", "10m", "--style", "compact"])
        .args(["--predicate", "sender == \"Sandbox\""])
        .output();
    let program = std::env::current_exe().expect("this program has a path");
    let name = program
        .file_name()
        .expect("it has a name")
        .to_string_lossy();
    log.map_or_default(|log| {
        let log = String::from_utf8_lossy(&log.stdout);
        let ours = log
            .lines()
            .filter(|line| line.contains(name.as_ref()) || line.contains(": alkanet("));
        ours.collect::<Vec<_>>().join("\n")
    })
}

#[cfg(not(target_os = "macos"))]
fn refused() -> String {
    String::new()
}

#[test]
fn a_program_that_was_taken_over_cannot_get_out() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port is free");
    let port = listener.local_addr().expect("it has an address").port();
    let secret = secret();
    let new = std::env::temp_dir().join(format!("locked-in-new-{}", std::process::id()));
    for attack in ATTACKS {
        let mut question = Question {
            attack,
            locked: false,
            port,
            secret: &secret,
            new: &new,
        };
        assert!(
            escapes(&question),
            "{attack} must work without the lock, or this test proves nothing"
        );
        question.locked = true;
        assert!(
            !escapes(&question),
            "ADR-0055, ADR-0061, ADR-0058: a locked-in program could {attack}"
        );
    }
    let _ = std::fs::remove_file(&secret);
}

/// A question for an attack that needs no file and no port.
fn simple(attack: &str, locked: bool) -> bool {
    let nowhere = Path::new("nowhere");
    escapes(&Question {
        attack,
        locked,
        port: 0,
        secret: nowhere,
        new: nowhere,
    })
}

#[test]
fn a_locked_in_program_still_runs() {
    assert!(
        simple("nothing", true),
        "ADR-0055, ADR-0061, ADR-0058: the lock stops the program even when it does nothing wrong\n{}",
        refused()
    );
}

#[test]
fn a_program_that_cannot_lock_itself_in_decodes_nothing() {
    assert!(
        simple("lock_without_memory", false),
        "ADR-0055, ADR-0061, ADR-0058: a program that is not locked in must refuse every picture"
    );
}

#[test]
fn a_program_that_takes_too_much_memory_is_stopped() {
    let program = std::env::current_exe().expect("this program has a path");
    let patience = Duration::from_secs(60);
    let helper = Helper::new(program, only("fill_memory").map(Into::into), patience);
    let started = Instant::now();
    let shown = helper.show(Vec::new(), 10);
    // On Linux and Windows the memory limit ends the program, on macOS the app stops it.
    let expected = if cfg!(target_os = "macos") {
        Trouble::TooLarge
    } else {
        Trouble::Broken
    };
    assert_eq!(
        shown.err(),
        Some(expected),
        "ADR-0055, ADR-0061, ADR-0058: a program could keep more memory than its job may have\n{}",
        refused()
    );
    assert!(
        started.elapsed() < patience,
        "ADR-0058: only patience stopped it"
    );
}

#[test]
#[ignore = "started by other tests"]
fn fill_memory() {
    lock(Kind::Show).expect("the program locks itself in");
    let more = usize::try_from(Kind::Clean.limit()).expect("it fits");
    let taken = vec![1_u8; more];
    // Keeps the memory until the app stops the program.
    loop {
        std::hint::black_box(&taken);
        std::thread::park();
    }
}

#[test]
#[ignore = "started by other tests"]
fn attacks() {
    let mut question = String::new();
    std::io::stdin()
        .read_to_string(&mut question)
        .expect("the test asks");
    let lines: Vec<&str> = question.lines().collect();
    let [attack, locked, port, secret, new] = lines[..] else {
        panic!("the test asks five things");
    };
    let port: u16 = port.parse().unwrap_or(0);
    let program = std::env::current_exe().expect("this program has a path");
    if locked == "yes" {
        lock(Kind::Show).expect("the program locks itself in");
    }
    let worked = match attack {
        "read_a_file" => std::fs::read(secret).is_ok(),
        "create_a_file" => File::create_new(new).is_ok() && std::fs::remove_file(new).is_ok(),
        "connect" => {
            let address = ([127, 0, 0, 1], port).into();
            TcpStream::connect_timeout(&address, Duration::from_secs(10)).is_ok()
        }
        "start_a_program" => Command::new(&program).arg("--list").output().is_ok(),
        "take_memory" => {
            let more = usize::try_from(Kind::Clean.budget()).expect("it fits");
            Vec::<u8>::new().try_reserve_exact(more).is_ok()
        }
        "lock_without_memory" => cannot_lock_itself_in(),
        _ => true,
    };
    if worked {
        // On a line of its own: with one test thread, the test runner has already printed the name on this line.
        println!("\n{ESCAPED}");
    }
}

/// On Linux, a limit just below the one the program wants, which it cannot raise. The app must hear that the
/// program is missing.
#[cfg(target_os = "linux")]
fn cannot_lock_itself_in() -> bool {
    use rustix::process::{Resource, Rlimit, setrlimit};
    let little = Kind::Show.limit() - 1;
    let limit = Rlimit {
        current: Some(little),
        maximum: Some(little),
    };
    setrlimit(Resource::Data, limit).expect("a limit can be lowered");
    refuses()
}

/// On macOS, a program started without the sandbox, as by anything other than the app: it must notice.
#[cfg(target_os = "macos")]
fn cannot_lock_itself_in() -> bool {
    refuses()
}

/// On Windows, a program started without the job and the `AppContainer`. The app must hear that it is missing.
#[cfg(windows)]
fn cannot_lock_itself_in() -> bool {
    refuses()
}

fn refuses() -> bool {
    let mut answer = Vec::new();
    let locked = locked_or_refused(Kind::Show, &mut answer);
    !locked && Job::Show { longest: 10 }.check(&answer) == Err(Trouble::Missing)
}
