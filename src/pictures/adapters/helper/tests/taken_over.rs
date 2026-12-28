// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What happens if the program that decodes was taken over by a picture. This file is also that program.

use alkanet_pictures_core::Trouble;
use alkanet_pictures_helper::Helper;
use std::io::Write;
use std::time::Duration;

/// Starts this test program again, with only the given function.
fn taken_over(function: &str, patience: Duration) -> Helper {
    let program = std::env::current_exe().expect("this program has a path");
    let arguments = ["--exact", function, "--ignored", "--nocapture"];
    Helper::new(program, arguments.map(Into::into), patience)
}

const LONG: Duration = Duration::from_secs(60);

#[test]
fn a_program_that_never_answers_is_stopped() {
    let helper = taken_over("waits_forever", Duration::from_millis(300));
    assert_eq!(helper.show(vec![1; 100_000], 10), Err(Trouble::Slow));
}

#[test]
fn a_program_cannot_fill_our_memory() {
    let helper = taken_over("writes_forever", LONG);
    assert_eq!(helper.show(vec![1], 10), Err(Trouble::Broken));
}

#[test]
fn a_program_that_crashes_gives_no_picture() {
    let helper = taken_over("crashes", LONG);
    assert_eq!(helper.clean(vec![1; 1_000_000], 10), Err(Trouble::Broken));
}

#[test]
fn the_program_learns_nothing_from_the_surroundings() {
    assert!(
        std::env::var_os("PATH").is_some(),
        "there is something to hide"
    );
    let helper = taken_over("waits_if_it_sees_our_settings", LONG);
    assert_eq!(helper.show(vec![1], 10), Err(Trouble::Broken));
}

#[test]
fn a_missing_program_is_reported() {
    let helper = Helper::new("there-is-no-such-program".into(), [], LONG);
    assert_eq!(helper.show(vec![1], 10), Err(Trouble::Missing));
}

#[test]
#[ignore = "started by other tests"]
fn waits_forever() {
    loop {
        std::thread::park();
    }
}

#[test]
#[ignore = "started by other tests"]
fn writes_forever() {
    while std::io::stdout().write_all(&[2; 1000]).is_ok() {}
}

#[test]
#[ignore = "started by other tests"]
fn crashes() {
    std::process::abort();
}

#[test]
#[ignore = "started by other tests"]
fn waits_if_it_sees_our_settings() {
    while std::env::var_os("PATH").is_some() {
        std::thread::park();
    }
}
