// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The programs that we may start. No other native program ever runs. See ADR-0029.

use std::env::consts::{ARCH, EXE_SUFFIX, OS};

const LIST: &str = include_str!("../programs.sha256");

/// A file, and the SHA-256 hash that it must have.
pub type Pin = (&'static str, [u8; 32]);

/// All files of the Tor program for this system. Empty if there is none.
#[must_use]
pub fn pinned() -> Vec<Pin> {
    of(OS, ARCH)
}

/// The name of the program among them.
#[must_use]
pub fn program() -> String {
    format!("tor{EXE_SUFFIX}")
}

fn of(system: &str, processor: &str) -> Vec<Pin> {
    let folder = format!("{system}-{processor}/");
    let lines = LIST.lines().filter_map(|line| line.split_once("  "));
    let ours = lines.filter_map(|(sum, path)| Some((path.strip_prefix(&folder)?, bytes(sum)?)));
    ours.collect()
}

fn bytes(sum: &str) -> Option<[u8; 32]> {
    let mut bytes = [0; 32];
    if sum.len() != 64 || !sum.is_ascii() {
        return None;
    }
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&sum[2 * index..2 * index + 2], 16).ok()?;
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::{LIST, bytes, of};

    #[test]
    fn every_line_is_understood() {
        let systems = [
            ("linux", "aarch64", "tor", 4),
            ("linux", "x86_64", "tor", 4),
            ("macos", "aarch64", "tor", 2),
            ("macos", "x86_64", "tor", 2),
            ("windows", "x86_64", "tor.exe", 1),
        ];
        let mut lines = 0;
        for (system, processor, program, files) in systems {
            let found = of(system, processor);
            assert_eq!(found.len(), files, "{system}");
            assert!(found.iter().any(|(name, _)| *name == program));
            lines += files;
        }
        assert_eq!(LIST.lines().count(), lines);
        assert_eq!(of("plan9", "x86_64").len(), 0);
    }

    #[test]
    fn a_damaged_hash_is_none() {
        assert_eq!(bytes(&"0f".repeat(32)), Some([15; 32]));
        for damaged in ["", "0f", &"0g".repeat(32), &"ä".repeat(32)] {
            assert_eq!(bytes(damaged), None);
        }
    }
}
