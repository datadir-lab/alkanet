// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The program checks, before it reads a picture, that the app started it inside the cage.

use super::{done, job};
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr;
use windows_sys::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TokenIsAppContainer};
use windows_sys::Win32::System::JobObjects::{
    JOB_OBJECT_LIMIT_ACTIVE_PROCESS, JOB_OBJECT_LIMIT_BREAKAWAY_OK,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOB_OBJECT_LIMIT_PROCESS_MEMORY,
    JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// Succeeds only in an `AppContainer`, in a job that lets this program commit at most `memory` bytes, start no other
/// program, never break away, and that kills it when the app lets go.
///
/// # Errors
/// If any of that does not hold, or the system does not tell. Then the program must decode nothing.
pub fn check(memory: u64) -> io::Result<()> {
    if !in_app_container()? {
        return Err(io::Error::other("not in an AppContainer"));
    }
    let limits = job::query(None)?;
    let basic = limits.BasicLimitInformation;
    let needed = JOB_OBJECT_LIMIT_PROCESS_MEMORY
        | JOB_OBJECT_LIMIT_ACTIVE_PROCESS
        | JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    let breakaway = JOB_OBJECT_LIMIT_BREAKAWAY_OK | JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK;
    let memory = usize::try_from(memory).unwrap_or(usize::MAX);
    let strict = basic.LimitFlags & needed == needed
        && basic.LimitFlags & breakaway == 0
        && basic.ActiveProcessLimit == 1
        && limits.ProcessMemoryLimit > 0
        && limits.ProcessMemoryLimit <= memory;
    if strict {
        Ok(())
    } else {
        Err(io::Error::other("not in a strict enough job"))
    }
}

fn in_app_container() -> io::Result<bool> {
    let mut token = ptr::null_mut();
    #[allow(unsafe_code, reason = "a system call")]
    // SAFETY: the pseudo handle of this program is always valid, and `token` is a place for the result.
    let result = unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token) };
    done(result)?;
    #[allow(unsafe_code, reason = "taking ownership of a handle")]
    // SAFETY: the call succeeded, so the handle is new and valid, and nothing else owns it.
    let token = unsafe { OwnedHandle::from_raw_handle(token) };
    let mut is: u32 = 0;
    let mut length = 0;
    let size = u32::try_from(size_of_val(&is)).map_err(io::Error::other)?;
    #[allow(unsafe_code, reason = "a system call")]
    // SAFETY: `token` is valid and may be queried; this class writes one `u32`, and `is` has room for it.
    let result = unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TokenIsAppContainer,
            ptr::from_mut(&mut is).cast(),
            size,
            &raw mut length,
        )
    };
    done(result)?;
    Ok(is != 0)
}
