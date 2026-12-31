// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Locks the program that decodes in, on macOS: the app starts it inside a sandbox. See ADR-0058.

use libproc::pid_rusage::{RUsageInfoV2, pidrusage};
use std::io;
use std::path::Path;

/// The rules of the sandbox. Everything that they do not allow is denied.
pub const PROFILE: &str = include_str!("macos.sb");

/// Applies the rules before the program runs. `sandbox_init` would need code that the compiler does not check
/// (ADR-0061).
const SANDBOX: &str = "/usr/bin/sandbox-exec";

/// A file that every Mac has and that the rules never allow. If the program can see it, it is not locked in.
const NEVER_ALLOWED: &str = "/private/etc/hosts";

/// `sandbox-exec -D PROGRAM=<path> -p <rules> <path>`. The path is a parameter, never text inside the rules.
///
/// # Errors
/// If the program has no real path, or its path has characters that the rules could misread.
pub fn sandboxed(program: &Path) -> io::Result<(&'static str, [String; 5])> {
    // The sandbox compares real paths: /var is /private/var on macOS.
    let program = program.canonicalize()?;
    let Some(path) = program.to_str().filter(|path| !path.contains(['"', '\\'])) else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the path of the program cannot be passed to the sandbox",
        ));
    };
    let start = [
        "-D".to_owned(),
        format!("PROGRAM={path}"),
        "-p".to_owned(),
        PROFILE.to_owned(),
        path.to_owned(),
    ];
    Ok((SANDBOX, start))
}

/// The program checks that it really runs inside the sandbox, so that it never decodes without it.
///
/// # Errors
/// If it can even see a file that the sandbox never allows.
pub fn lock() -> io::Result<()> {
    if Path::new(NEVER_ALLOWED).exists() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "the program runs outside the sandbox",
        ));
    }
    Ok(())
}

/// How much memory the program uses, as the system counts it for its memory pressure.
pub fn footprint(pid: u32) -> Option<u64> {
    let pid = i32::try_from(pid).ok()?;
    let usage = pidrusage::<RUsageInfoV2>(pid).ok()?;
    Some(usage.ri_phys_footprint)
}
