// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A program in the cage runs, reads its input and answers. This file is also that program. See ADR-0061.

#![cfg(windows)]

use alkanet_pictures_cage::{check, start};
use std::ffi::OsString;
use std::io::{Read, Write};

const MEMORY: u64 = 256 << 20;

#[test]
fn a_caged_program_runs_and_answers() {
    let program = std::env::current_exe().expect("this program has a path");
    let arguments: Vec<OsString> = ["--exact", "answers", "--ignored", "--nocapture"]
        .map(Into::into)
        .to_vec();
    let mut caged = start(&program, &arguments, MEMORY).expect("ADR-0061: the cage starts");
    let (mut input, mut output) = caged.pipes().expect("it has pipes");
    let _ = input.write_all(b"question");
    drop(input);
    let mut answer = String::new();
    let _ = output.read_to_string(&mut answer);
    let code = caged.wait().expect("the system tells how it ended");
    println!("ended with {code:#x}, said: {answer}");
    assert!(
        answer.lines().any(|line| line == "inside: question"),
        "ADR-0061: the caged program ended with {code:#x} and said {answer:?}"
    );
}

#[test]
#[ignore = "started by other tests"]
fn answers() {
    let mut question = String::new();
    let _ = std::io::stdin().read_to_string(&mut question);
    let place = if check(MEMORY).is_ok() {
        "inside"
    } else {
        "outside"
    };
    println!("{place}: {question}");
}
