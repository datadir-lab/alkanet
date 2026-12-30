// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What a program that a picture took over can still do once it is locked in. See ADR-0055.
//! This file is also that program. Only Linux locks it in so far (#148).

#![cfg(target_os = "linux")]

use alkanet_pictures_core::{Job, Trouble};
use alkanet_pictures_helper::{Kind, lock, locked_or_refused};
use rustix::process::{Resource, Rlimit, setrlimit};
use std::fs::File;
use std::net::{TcpListener, TcpStream};
use std::process::{Command, Stdio};

/// What the attack prints if it worked.
const ESCAPED: &str = "escaped";

const ATTACKS: [&str; 5] = [
    "read_a_file",
    "create_a_file",
    "connect",
    "start_a_program",
    "take_memory",
];

/// Starts this program again with one attack, locked in or not, and says whether the attack worked.
fn escapes(attack: &str, locked: bool, port: u16) -> bool {
    let program = std::env::current_exe().expect("this program has a path");
    let output = Command::new(program)
        .args(["--exact", "attacks", "--ignored", "--nocapture"])
        .env("ATTACK", attack)
        .env("LOCKED", if locked { "yes" } else { "no" })
        .env("PORT", port.to_string())
        .stderr(Stdio::null())
        .output()
        .expect("this program starts");
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .any(|line| line == ESCAPED)
}

#[test]
fn a_program_that_was_taken_over_cannot_get_out() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port is free");
    let port = listener.local_addr().expect("it has an address").port();
    for attack in ATTACKS {
        assert!(
            escapes(attack, false, port),
            "{attack} must work without the lock, or this test proves nothing"
        );
        assert!(
            !escapes(attack, true, port),
            "ADR-0055: a locked-in program could {attack}"
        );
    }
}

#[test]
fn a_locked_in_program_still_runs() {
    assert!(
        escapes("nothing", true, 0),
        "ADR-0055: the lock stops the program even when it does nothing wrong"
    );
}

#[test]
fn a_program_that_cannot_lock_itself_in_decodes_nothing() {
    assert!(
        escapes("lock_without_memory", false, 0),
        "ADR-0055: a program that is not locked in must refuse every picture"
    );
}

#[test]
#[ignore = "started by other tests"]
fn attacks() {
    let attack = std::env::var("ATTACK").expect("the test names an attack");
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|port| port.parse().ok())
        .unwrap_or(0);
    let file = std::env::current_exe().expect("this program has a path");
    let new = std::env::temp_dir().join(format!("locked-in-{}", std::process::id()));
    if std::env::var("LOCKED").as_deref() == Ok("yes") {
        lock(Kind::Show).expect("the program locks itself in");
    }
    let worked = match attack.as_str() {
        "read_a_file" => std::fs::read(&file).is_ok(),
        "create_a_file" => File::create_new(&new).is_ok() && std::fs::remove_file(&new).is_ok(),
        "connect" => TcpStream::connect(("127.0.0.1", port)).is_ok(),
        "start_a_program" => Command::new(&file).arg("--list").output().is_ok(),
        "take_memory" => {
            let more = usize::try_from(Kind::Clean.budget()).expect("it fits");
            Vec::<u8>::new().try_reserve_exact(more).is_ok()
        }
        "lock_without_memory" => cannot_lock_itself_in(),
        _ => true,
    };
    if worked {
        println!("{ESCAPED}");
    }
}

/// A limit just below the one the program wants, which it cannot raise. The app must hear that the program is missing.
fn cannot_lock_itself_in() -> bool {
    let little = Kind::Show.limit() - 1;
    let limit = Rlimit {
        current: Some(little),
        maximum: Some(little),
    };
    setrlimit(Resource::Data, limit).expect("a limit can be lowered");
    let mut answer = Vec::new();
    let locked = locked_or_refused(Kind::Show, &mut answer);
    !locked && Job::Show { longest: 10 }.check(&answer) == Err(Trouble::Missing)
}
