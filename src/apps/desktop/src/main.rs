// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The desktop app: `alkanet [folder]`. Another folder is another identity.

// Without this, Windows opens a console window next to the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let first = std::env::args_os().nth(1).map(PathBuf::from);
    // The tools for pictures have arguments that start with a dash.
    let chosen = first.filter(|path| !path.to_string_lossy().starts_with('-'));
    let Some(folder) = chosen.or_else(alkanet_desktop::usual_folder) else {
        eprintln!("The system names no folder for data. Please start with: alkanet <folder>");
        return ExitCode::FAILURE;
    };
    alkanet_desktop::run(folder);
    ExitCode::SUCCESS
}
