// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The Windows lock. Every handle, SID, ACL and attribute list is owned by a type that frees it on every path.

mod check;
mod container;
mod desktop;
mod job;
mod spawn;
mod text;

pub use check::check;
pub use spawn::{Caged, start};

use std::io;
use windows_sys::Win32::Foundation::WIN32_ERROR;
use windows_sys::core::BOOL;

/// The result of a system call that returns `FALSE` and sets the last error when it fails.
fn done(result: BOOL) -> io::Result<()> {
    if result == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// The result of a system call that returns its error.
fn win32(error: WIN32_ERROR) -> io::Result<()> {
    if error == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(
            i32::try_from(error).unwrap_or(i32::MAX),
        ))
    }
}
