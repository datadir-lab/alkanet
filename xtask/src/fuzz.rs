// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Runs one fuzz target of `tests/fuzz` with the nightly pinned there (ADR-0064).
//!
//! The gate never runs it. A person or a scheduled job does, on Linux.

use std::fs;
use std::path::Path;
use std::process::Command;

const FOLDER: &str = "tests/fuzz";
const SECONDS: u64 = 60;
/// A single allocation above this fails the run: no decoder needs that much for 80,000 bytes.
const ALLOCATION_MB: u32 = 256;
/// The whole process. The address sanitizer keeps freed memory for a while, so this is libFuzzer's default.
const MEMORY_MB: u32 = 2_048;
/// Above the largest event (65,536 bytes) and envelope (80,000 bytes), so that size limits are tried too.
/// libFuzzer tries at most 4,096 bytes by default.
const MAX_LENGTH: u32 = 81_920;

pub fn run(args: &[&str]) -> Result<(), String> {
    let (target, seconds) = parse(args)?;
    let folder = Path::new(FOLDER);
    if !folder
        .join("fuzz_targets")
        .join(format!("{target}.rs"))
        .is_file()
    {
        return Err(format!("{FOLDER}/fuzz_targets has no target `{target}`"));
    }
    let pin = fs::read_to_string(folder.join("rust-toolchain.toml"))
        .map_err(|error| format!("{FOLDER}/rust-toolchain.toml: {error}"))?;
    let nightly = nightly(&pin)?;
    require(
        nightly,
        &["--version"],
        &format!("fuzzing needs rustup and {nightly}: rustup toolchain install {nightly}"),
    )?;
    require(
        nightly,
        &["fuzz", "--version"],
        &format!("fuzzing needs cargo-fuzz: cargo +{nightly} install cargo-fuzz --locked"),
    )?;
    // New inputs go to the first folder, so that the committed seeds stay as they are.
    let found = format!("target/corpus/{target}");
    fs::create_dir_all(folder.join(&found)).map_err(|error| format!("{found}: {error}"))?;
    println!("Fuzzing {target} for {seconds} seconds with {nightly}");
    let status = Command::new("cargo")
        .args(arguments(nightly, target, &found, seconds))
        .current_dir(folder)
        .status()
        .map_err(|error| format!("cannot run cargo: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "fuzzing {target} found a problem ({status}). Its input is in {FOLDER}/artifacts/{target}. \
             Turn it into a named regression test."
        ))
    }
}

/// `<target> [--seconds N]`.
fn parse<'a>(args: &[&'a str]) -> Result<(&'a str, u64), String> {
    match args {
        [target] => Ok((target, SECONDS)),
        [target, "--seconds", seconds] => seconds
            .parse()
            .ok()
            .filter(|seconds| *seconds > 0)
            .map(|seconds| (*target, seconds))
            .ok_or_else(|| format!("--seconds needs a number above 0, not `{seconds}`")),
        _ => Err("usage: cargo xtask fuzz <target> [--seconds N]".to_owned()),
    }
}

/// The channel, which must be a dated nightly such as `nightly-2026-12-20`.
fn nightly(pin: &str) -> Result<&str, String> {
    let channel = pin
        .lines()
        .find_map(|line| line.trim().strip_prefix("channel = \""))
        .and_then(|rest| rest.strip_suffix('"'))
        .ok_or(format!("{FOLDER}/rust-toolchain.toml has no channel"))?;
    let date = channel.strip_prefix("nightly-").unwrap_or_default();
    let parts: Vec<&str> = date.split('-').collect();
    let dated = parts.len() == 3
        && parts.iter().zip([4, 2, 2]).all(|(part, length)| {
            part.len() == length && part.chars().all(|digit| digit.is_ascii_digit())
        });
    if dated {
        Ok(channel)
    } else {
        Err(format!(
            "{FOLDER}/rust-toolchain.toml pins \"{channel}\". Pin a dated nightly, such as nightly-2026-12-20."
        ))
    }
}

fn require(nightly: &str, args: &[&str], message: &str) -> Result<(), String> {
    let output = Command::new("cargo")
        .arg(format!("+{nightly}"))
        .args(args)
        .output();
    match output {
        Ok(output) if output.status.success() => Ok(()),
        _ => Err(message.to_owned()),
    }
}

fn arguments(nightly: &str, target: &str, found: &str, seconds: u64) -> Vec<String> {
    let run = ["fuzz", "run", "--fuzz-dir", ".", target, found];
    let mut arguments = vec![format!("+{nightly}")];
    arguments.extend(run.map(str::to_owned));
    arguments.push(format!("corpus/{target}"));
    arguments.push("--".to_owned());
    arguments.push(format!("-max_total_time={seconds}"));
    arguments.push(format!("-rss_limit_mb={MEMORY_MB}"));
    arguments.push(format!("-malloc_limit_mb={ALLOCATION_MB}"));
    arguments.push(format!("-max_len={MAX_LENGTH}"));
    arguments
}

#[cfg(test)]
mod tests {
    use super::{arguments, nightly, parse};

    #[test]
    fn the_target_and_its_time_are_read() {
        assert_eq!(parse(&["event"]), Ok(("event", 60)));
        assert_eq!(parse(&["event", "--seconds", "600"]), Ok(("event", 600)));
        for wrong in [
            &[][..],
            &["event", "--seconds", "0"],
            &["event", "--seconds", "x"],
        ] {
            assert!(parse(wrong).is_err(), "{wrong:?}");
        }
    }

    #[test]
    fn only_a_dated_nightly_is_accepted() {
        let pin = "[toolchain]\nchannel = \"nightly-2026-12-20\"\n";
        assert_eq!(nightly(pin), Ok("nightly-2026-12-20"));
        for channel in [
            "nightly",
            "nightly-2026-12",
            "stable",
            "1.100.1",
            "nightly-26-12-20",
        ] {
            let pin = format!("channel = \"{channel}\"");
            assert!(nightly(&pin).is_err(), "{channel}");
        }
    }

    #[test]
    fn new_inputs_do_not_change_the_committed_seeds() {
        let arguments = arguments("nightly-2026-12-20", "event", "target/corpus/event", 5);
        let found = arguments
            .iter()
            .position(|one| one == "target/corpus/event");
        let seeds = arguments.iter().position(|one| one == "corpus/event");
        assert!(found < seeds, "{arguments:?}");
        let limits = [
            "-max_total_time=5",
            "-rss_limit_mb=2048",
            "-malloc_limit_mb=256",
            "-max_len=81920",
        ];
        for limit in limits {
            assert!(arguments.contains(&limit.to_owned()), "{limit}");
        }
    }
}
