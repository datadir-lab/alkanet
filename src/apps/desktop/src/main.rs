// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The desktop app: `alkanet [folder]`. Another folder is another identity.

// Without this, Windows opens a console window next to the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use alkanet_desktop::decoding;
use alkanet_messaging_ui::tr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn main() -> ExitCode {
    let first = std::env::args_os().nth(1).map(PathBuf::from);
    if first.as_deref() == Some(Path::new(decoding::ARGUMENT)) {
        let done = decoding::run(std::io::stdin().lock(), std::io::stdout().lock());
        return done.map_or(ExitCode::FAILURE, |()| ExitCode::SUCCESS);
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
