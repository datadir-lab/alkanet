// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The desktop app: `alkanet [folder]`. Another folder is another identity.

// Without this, Windows opens a console window next to the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use alkanet_desktop::decoding;
use alkanet_messaging_ui::tr;
use alkanet_pictures_helper::{Kind, locked_or_refused};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn main() -> ExitCode {
    let first = std::env::args_os().nth(1).map(PathBuf::from);
    if first.as_deref() == Some(Path::new(decoding::ARGUMENT)) {
        let kind = std::env::args_os().nth(2);
        return decode(kind.as_deref().and_then(Kind::from_argument));
    }
    // The tools for pictures have arguments that start with a dash.
    let chosen = first.filter(|path| !path.to_string_lossy().starts_with('-'));
    let Some(folder) = chosen.or_else(alkanet_desktop::usual_folder) else {
        eprintln!("{}", tr!("open.no-folder"));
        return ExitCode::FAILURE;
    };
    alkanet_desktop::run(folder);
    ExitCode::SUCCESS
}

/// One picture, in a program that has given up its rights before it reads the first byte (ADR-0055).
fn decode(kind: Option<Kind>) -> ExitCode {
    let mut output = std::io::stdout().lock();
    let Some(kind) = kind else {
        return ExitCode::FAILURE;
    };
    // Still the only thread, so the lock holds for every thread that follows.
    if !locked_or_refused(kind, &mut output) {
        return ExitCode::FAILURE;
    }
    let done = decoding::run_only(kind, std::io::stdin().lock(), output);
    done.map_or(ExitCode::FAILURE, |()| ExitCode::SUCCESS)
}
