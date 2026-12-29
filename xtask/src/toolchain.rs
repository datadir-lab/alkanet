// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The Rust in use is exactly the one that `rust-toolchain.toml` pins. See ADR-0053.

use std::process::Command;

pub fn check() -> Result<(), String> {
    let file = std::fs::read_to_string("rust-toolchain.toml")
        .map_err(|error| format!("rust-toolchain.toml: {error}"))?;
    let pinned = pinned(&file)?;
    let output = Command::new("rustc")
        .arg("--version")
        .output()
        .map_err(|error| format!("cannot run rustc: {error}"))?;
    compare(pinned, &String::from_utf8_lossy(&output.stdout))
}

/// The `channel`, which must be an exact version such as `1.2.3`.
fn pinned(file: &str) -> Result<&str, String> {
    let channel = file
        .lines()
        .find_map(|line| line.trim().strip_prefix("channel = \""))
        .and_then(|rest| rest.strip_suffix('"'))
        .ok_or("rust-toolchain.toml has no channel")?;
    let parts: Vec<&str> = channel.split('.').collect();
    let exact = parts.len() == 3
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.chars().all(|digit| digit.is_ascii_digit()));
    if exact {
        Ok(channel)
    } else {
        Err(format!(
            "rust-toolchain.toml pins \"{channel}\". Pin an exact version, such as 1.2.3."
        ))
    }
}

fn compare(pinned: &str, version: &str) -> Result<(), String> {
    if version.starts_with(&format!("rustc {pinned} ")) {
        return Ok(());
    }
    Err(format!(
        "rust-toolchain.toml pins {pinned}, but this is {}. Install rustup, which uses the pin.",
        version.trim()
    ))
}

#[cfg(test)]
mod tests {
    use super::{compare, pinned};

    #[test]
    fn the_pin_is_an_exact_version() {
        assert_eq!(
            pinned("[toolchain]\nchannel = \"1.100.1\"\n"),
            Ok("1.100.1")
        );
        for file in [
            "channel = \"stable\"",
            "channel = \"1.100\"",
            "",
            "channel = \"1.x.1\"",
        ] {
            assert!(pinned(file).is_err(), "{file}");
        }
    }

    #[test]
    fn another_rust_fails() {
        assert_eq!(
            compare("1.100.1", "rustc 1.100.1 (abc 2026-11-05)\n"),
            Ok(())
        );
        assert!(compare("1.100.1", "rustc 1.100.10 (abc 2026-11-05)").is_err());
        assert!(compare("1.100.1", "").is_err());
    }
}
