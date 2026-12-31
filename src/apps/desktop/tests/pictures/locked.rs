// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The locked-in program still does its work, and only the work it was started for. See ADR-0055 and ADR-0058.

use super::photo::encode;
use super::{MOST, helper};
use alkanet_desktop::decoding;
use alkanet_pictures_core::{Job, Trouble};
#[cfg(target_os = "linux")]
use alkanet_pictures_helper::START;
use alkanet_pictures_helper::{Kind, command};
use std::io::Write;
#[cfg(target_os = "linux")]
use std::process::Command;
use std::process::Stdio;

#[test]
fn the_largest_phone_photo_is_cleaned_inside_the_lock() {
    // 64 million pixels, as large as an own photo may be. The JPEG encoder of the tests stops at 64 MiB.
    let (width, height) = (8000_u32, 8000_u32);
    let shade = |at: u32| u8::try_from(at / 32 % 256).expect("it is a byte");
    let row = move |y: u32| (0..width).flat_map(move |x| [shade(x), shade(y), 128]);
    let rgb: Vec<u8> = (0..height).flat_map(row).collect();
    let photo = rune_codecs::png::encode_rgb8(width, height, &rgb).expect("a drawing");
    let cleaned = helper()
        .clean(photo, MOST)
        .expect("ADR-0055: the lock refused a real photo");
    let shown = helper()
        .show(cleaned, 1600)
        .expect("ADR-0055: the lock refused a picture from a chat");
    assert_eq!((shown.width(), shown.height()), (1600, 1600));
}

#[test]
fn a_program_started_to_show_cleans_nothing() {
    let question = [
        &Job::Clean { most: MOST }.to_bytes()[..],
        &encode(8, 8, |_, _| [9; 3]),
    ]
    .concat();
    // Started as the app starts it, so that it is locked in on every system.
    let app = std::path::Path::new(env!("CARGO_BIN_EXE_alkanet"));
    let mut program = command(app, [decoding::ARGUMENT], Kind::Show)
        .expect("the app can be locked in")
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("the app starts");
    let mut input = program.stdin.take().expect("it has an input");
    input.write_all(&question).expect("it reads the question");
    drop(input);
    let answer = program.wait_with_output().expect("it answers").stdout;
    assert_eq!(
        Job::Clean { most: MOST }.check(&answer),
        Err(Trouble::Unknown),
        "ADR-0055: the memory limit was set for another job"
    );
}

/// The real app, waiting for a picture: it has locked itself in, and needs little memory for that.
#[cfg(target_os = "linux")]
#[test]
fn the_program_starts_with_little_memory() {
    let program = Command::new(env!("CARGO_BIN_EXE_alkanet"))
        .args([decoding::ARGUMENT, "clean"])
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .expect("the app starts");
    let status = format!("/proc/{}/status", program.id());
    let field = |text: &str, name: &str| {
        let line = text.lines().find(|line| line.starts_with(name))?;
        line.split_whitespace().nth(1)?.parse::<u64>().ok()
    };
    let locked = loop {
        let text = std::fs::read_to_string(&status).expect("Linux describes the program");
        if field(&text, "Seccomp:") == Some(2) {
            break text;
        }
        std::thread::yield_now();
    };
    let limits = std::fs::read_to_string(format!("/proc/{}/limits", program.id()));
    drop(program);
    assert_eq!(
        field(&locked, "NoNewPrivs:"),
        Some(1),
        "ADR-0055: it can gain rights"
    );
    let data = field(&locked, "VmData:").expect("Linux tells the size") * 1024;
    assert!(
        data < START,
        "ADR-0055: {data} bytes before the first picture, more than {START}"
    );
    let most = Kind::Clean.limit().to_string();
    let limits = limits.expect("Linux tells the limits");
    let line = limits
        .lines()
        .find(|line| line.starts_with("Max data size"));
    assert!(
        line.is_some_and(|line| line.split_whitespace().filter(|n| *n == most).count() == 2),
        "ADR-0055: the memory limit is not {most}: {line:?}"
    );
}
