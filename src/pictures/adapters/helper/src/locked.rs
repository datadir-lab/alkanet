// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The program that decodes gives up its rights before it reads a picture. See ADR-0055.

use alkanet_pictures_core::{Answer, Job, Trouble};
use std::ffi::OsStr;
use std::io::Write;

/// What the program needs for its data before it reads a picture. It measured less than 1 MiB on Linux in 2026,
/// and `the_program_starts_with_little_memory` keeps it below this.
pub const START: u64 = 16 << 20;

/// What the program is started for. Its memory limit follows from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A picture from a chat, at most 1600 pixels on each side.
    Show,
    /// A photo of our own, with up to 64 million pixels.
    Clean,
}

impl Kind {
    #[must_use]
    pub const fn of(job: Job) -> Self {
        match job {
            Job::Show { .. } => Self::Show,
            Job::Clean { .. } | Job::Portrait { .. } => Self::Clean,
        }
    }

    /// How the app tells the program, after its first argument.
    #[must_use]
    pub const fn argument(self) -> &'static str {
        match self {
            Self::Show => "show",
            Self::Clean => "clean",
        }
    }

    #[must_use]
    pub fn from_argument(argument: &OsStr) -> Option<Self> {
        [Self::Show, Self::Clean]
            .into_iter()
            .find(|kind| OsStr::new(kind.argument()) == argument)
    }

    /// How much memory a job may use on top of what the program needs to start.
    #[must_use]
    pub const fn budget(self) -> u64 {
        match self {
            Self::Show => 64 << 20,
            Self::Clean => 512 << 20,
        }
    }

    /// The most memory that the program may have for its data: what it needs to start, and the budget.
    #[must_use]
    pub const fn limit(self) -> u64 {
        START + self.budget()
    }

    /// Whether the program may do this job. It does no other.
    #[must_use]
    pub fn allows(self, job: Job) -> bool {
        Self::of(job) == self
    }
}

/// Gives up every right that decoding does not need. Call it before any other thread starts, and before the
/// first byte of a picture is read.
///
/// On Linux: a memory limit, no new rights, no files and no network (Landlock), and only the system calls
/// that decoding uses (seccomp). On macOS: the app started it inside a sandbox, and it checks that the sandbox
/// is on; the app watches its memory, because macOS refuses a memory limit (ADR-0058). On Windows, the app has
/// already started it locked in (`start`): it checks that it is in an `AppContainer` and in a job at least as
/// strict as `kind` needs (ADR-0061).
///
/// # Errors
/// If the memory limit or the system calls cannot be limited, or the sandbox is off, or on Windows, if the
/// program is not locked in. The program must then decode nothing.
pub fn lock(kind: Kind) -> std::io::Result<()> {
    #[cfg(target_os = "linux")]
    return crate::linux::lock(kind.limit());
    #[cfg(target_os = "macos")]
    {
        let _ = kind;
        crate::macos::lock()
    }
    #[cfg(windows)]
    return alkanet_pictures_cage::check(kind.limit());
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        let _ = kind;
        Ok(())
    }
}

/// Locks the program in. If that fails, it answers that it cannot decode, and returns `false`.
pub fn locked_or_refused(kind: Kind, mut output: impl Write) -> bool {
    if lock(kind).is_ok() {
        return true;
    }
    let refused = Answer::Refused(Trouble::Missing).to_bytes();
    let _ = output.write_all(&refused).and_then(|()| output.flush());
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kind_survives_its_argument() {
        for kind in [Kind::Show, Kind::Clean] {
            assert_eq!(Kind::from_argument(OsStr::new(kind.argument())), Some(kind));
        }
        assert_eq!(Kind::from_argument(OsStr::new("anything")), None);
    }

    #[test]
    fn a_program_does_only_its_own_kind_of_job() {
        assert!(Kind::Show.allows(Job::Show { longest: 1 }));
        assert!(!Kind::Show.allows(Job::Clean { most: 1 }));
        assert!(!Kind::Clean.allows(Job::Show { longest: 1 }));
    }
}
