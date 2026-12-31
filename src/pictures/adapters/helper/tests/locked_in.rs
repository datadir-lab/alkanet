// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What a program that a picture took over can still do once it is locked in. See ADR-0055 and ADR-0058.
//! This file is also that program. Linux and macOS lock it in so far (#148).

#![cfg(any(target_os = "linux", target_os = "macos"))]

use alkanet_pictures_core::{Job, Trouble};
use alkanet_pictures_helper::{Helper, Kind, command, lock, locked_or_refused};
use std::fs::File;
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// What the attack prints if it worked.
const ESCAPED: &str = "escaped";

/// How this program starts itself again for one test that is otherwise ignored.
fn only(test: &str) -> [&str; 4] {
    ["--exact", test, "--ignored", "--nocapture"]
}

/// On macOS, the system refuses a memory limit; the app watches the memory instead, see
/// `a_program_that_takes_too_much_memory_is_stopped`.
#[cfg(target_os = "linux")]
const ATTACKS: &[&str] = &[
    "read_a_file",
    "create_a_file",
    "connect",
    "start_a_program",
    "take_memory",
];
#[cfg(target_os = "macos")]
const ATTACKS: &[&str] = &["read_a_file", "create_a_file", "connect", "start_a_program"];

/// A file of the person that the program must not read. The test makes it itself.
fn secret() -> PathBuf {
    let file = std::env::temp_dir().join(format!("locked-in-secret-{}", std::process::id()));
    std::fs::write(&file, "a secret of the person").expect("a file can be written");
    file
}

/// Starts this program again with one attack, locked in as the app starts it or not, and says whether it worked.
fn escapes(attack: &str, locked: bool, port: u16, file: &Path) -> bool {
    run(attack, locked, port, file).0
}

/// Whether the attack worked, and what the program wrote about errors.
fn run(attack: &str, locked: bool, port: u16, file: &Path) -> (bool, String) {
    let program = std::env::current_exe().expect("this program has a path");
    let mut started = if locked {
        command(&program, only("attacks"), Kind::Show).expect("the program can be locked in")
    } else {
        let mut plain = Command::new(&program);
        plain.args(only("attacks"));
        plain
    };
    let output = started
        .env("ATTACK", attack)
        .env("LOCKED", if locked { "yes" } else { "no" })
        .env("PORT", port.to_string())
        .env("FILE", file)
        .stderr(Stdio::piped())
        .output()
        .expect("this program starts");
    let worked = String::from_utf8_lossy(&output.stdout)
        .lines()
        .any(|line| line == ESCAPED);
    (worked, String::from_utf8_lossy(&output.stderr).into_owned())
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

#[cfg(target_os = "linux")]
fn refused() -> String {
    String::new()
}

#[test]
fn a_program_that_was_taken_over_cannot_get_out() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port is free");
    let port = listener.local_addr().expect("it has an address").port();
    let file = secret();
    for attack in ATTACKS {
        assert!(
            escapes(attack, false, port, &file),
            "{attack} must work without the lock, or this test proves nothing"
        );
        assert!(
            !escapes(attack, true, port, &file),
            "ADR-0055, ADR-0058: a locked-in program could {attack}"
        );
    }
    let _ = std::fs::remove_file(file);
}

#[test]
fn a_locked_in_program_still_runs() {
    let (runs, errors) = run("nothing", true, 0, Path::new(""));
    assert!(
        runs,
        "ADR-0055, ADR-0058: the lock stops the program even when it does nothing wrong: {errors}\n{}",
        refused()
    );
}

#[test]
fn a_program_that_cannot_lock_itself_in_decodes_nothing() {
    assert!(
        escapes("cannot_lock", false, 0, Path::new("")),
        "ADR-0055, ADR-0058: a program that is not locked in must refuse every picture"
    );
}

#[test]
fn a_program_that_takes_too_much_memory_is_stopped() {
    let program = std::env::current_exe().expect("this program has a path");
    let patience = Duration::from_secs(60);
    let helper = Helper::new(program, only("fill_memory").map(Into::into), patience);
    let started = Instant::now();
    let shown = helper.show(Vec::new(), 10);
    // On Linux the memory limit ends the program, on macOS the app stops it.
    let expected = if cfg!(target_os = "macos") {
        Trouble::TooLarge
    } else {
        Trouble::Broken
    };
    assert_eq!(
        shown.err(),
        Some(expected),
        "ADR-0055, ADR-0058: a program could keep more memory than its job may have\n{}",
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
    let attack = std::env::var("ATTACK").expect("the test names an attack");
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|port| port.parse().ok())
        .unwrap_or(0);
    let file = std::env::var_os("FILE").map_or_default(PathBuf::from);
    let program = std::env::current_exe().expect("this program has a path");
    let new = std::env::temp_dir().join(format!("locked-in-{}", std::process::id()));
    if std::env::var("LOCKED").as_deref() == Ok("yes") {
        lock(Kind::Show).expect("the program locks itself in");
    }
    let worked = match attack.as_str() {
        "read_a_file" => std::fs::read(&file).is_ok(),
        "create_a_file" => File::create_new(&new).is_ok() && std::fs::remove_file(&new).is_ok(),
        "connect" => TcpStream::connect(("127.0.0.1", port)).is_ok(),
        "start_a_program" => Command::new(&program).arg("--list").output().is_ok(),
        "take_memory" => {
            let more = usize::try_from(Kind::Clean.budget()).expect("it fits");
            Vec::<u8>::new().try_reserve_exact(more).is_ok()
        }
        "cannot_lock" => cannot_lock_itself_in(),
        _ => true,
    };
    if worked {
        // On a line of its own: with one test thread, the test runner has already printed the name on this line.
        println!("\n{ESCAPED}");
    }
}

/// The app must hear that the program is missing when it cannot lock itself in.
fn cannot_lock_itself_in() -> bool {
    take_away_what_the_lock_needs();
    let mut answer = Vec::new();
    let locked = locked_or_refused(Kind::Show, &mut answer);
    !locked && Job::Show { longest: 10 }.check(&answer) == Err(Trouble::Missing)
}

/// A memory limit just below the one the program wants, which it cannot raise.
#[cfg(target_os = "linux")]
fn take_away_what_the_lock_needs() {
    use rustix::process::{Resource, Rlimit, setrlimit};
    let little = Kind::Show.limit() - 1;
    let limit = Rlimit {
        current: Some(little),
        maximum: Some(little),
    };
    setrlimit(Resource::Data, limit).expect("a limit can be lowered");
}

/// Started without the sandbox, as by anything other than the app: the program must notice.
#[cfg(target_os = "macos")]
const fn take_away_what_the_lock_needs() {}
