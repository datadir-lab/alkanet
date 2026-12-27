// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Gets the official Tor program for the tests in `tests/tor`. See ADR-0028.
//!
//! Nothing is unpacked before its hash is the one in `tests/tor/tor.sha256`.

use std::env::consts::{ARCH, OS};
use std::fs;
use std::path::Path;
use std::process::Command;

const PINNED: &str = include_str!("../../tests/tor/tor.sha256");
const SOURCE: &str = "https://dist.torproject.org/torbrowser";
const FOLDER: &str = "target/tor";

/// Prints the folder with the program.
pub fn fetch() -> Result<(), String> {
    let (sum, archive) = pinned(PINNED, OS, ARCH)
        .ok_or_else(|| format!("No Tor is pinned for {OS} on {ARCH}, see tests/tor/README.md"))?;
    let folder = Path::new(FOLDER);
    fs::create_dir_all(folder).map_err(|error| format!("{FOLDER}: {error}"))?;
    if !matches!(sum_of(folder, archive), Ok(found) if found == sum) {
        let source = format!("{SOURCE}/{}/{archive}", version(archive));
        let options = "--fail --silent --show-error --location --retry 3 --max-time 300 --output";
        let download: Vec<&str> = options.split(' ').chain([archive, &source]).collect();
        run(folder, "curl", &download)?;
        let found = sum_of(folder, archive)?;
        if found != sum {
            let _ = fs::remove_file(folder.join(archive));
            return Err(format!("{archive} has the hash {found}, expected {sum}"));
        }
    }
    let unpacked = folder.join(&sum[..16]);
    if !unpacked.exists() {
        unpack(folder, archive, &unpacked).map_err(|error| format!("{archive}: {error}"))?;
    }
    let program = fs::canonicalize(unpacked.join("tor"));
    let program = program.map_err(|error| format!("{archive} has no program: {error}"))?;
    println!("{}", program.display());
    Ok(())
}

/// Unpacks beside the folder and renames it, so that an interrupted run leaves nothing half done.
fn unpack(folder: &Path, archive: &str, to: &Path) -> Result<(), String> {
    let unfinished = folder.join("unfinished");
    let _ = fs::remove_dir_all(&unfinished);
    fs::create_dir_all(&unfinished).map_err(|error| error.to_string())?;
    run(folder, "tar", &["-xzf", archive, "-C", "unfinished", "tor"])?;
    fs::rename(&unfinished, to).map_err(|error| error.to_string())
}

fn pinned<'a>(list: &'a str, os: &str, arch: &str) -> Option<(&'a str, &'a str)> {
    let start = format!("tor-expert-bundle-{os}-{arch}-");
    let mut lines = list.lines().filter_map(|line| line.split_once("  "));
    lines.find(|(sum, archive)| sum.len() == 64 && archive.starts_with(&start))
}

fn version(archive: &str) -> &str {
    let name = archive.trim_end_matches(".tar.gz");
    name.rsplit('-').next().unwrap_or(name)
}

/// Every system has at least one of these programs.
fn sum_of(folder: &Path, file: &str) -> Result<String, String> {
    let ways: [(&str, &[&str]); 3] = [
        ("sha256sum", &[file]),
        ("shasum", &["-a", "256", file]),
        ("certutil", &["-hashfile", file, "SHA256"]),
    ];
    let printed = ways
        .iter()
        .find_map(|(program, arguments)| run(folder, program, arguments).ok());
    let printed = printed.ok_or_else(|| format!("cannot read the hash of {file}"))?;
    let is_sum =
        |word: &&str| word.len() == 64 && word.bytes().all(|byte| byte.is_ascii_hexdigit());
    let sum = printed.split_whitespace().find(is_sum);
    sum.map(str::to_ascii_lowercase)
        .ok_or_else(|| format!("no hash in: {printed}"))
}

fn run(folder: &Path, program: &str, arguments: &[&str]) -> Result<String, String> {
    let mut command = Command::new(program);
    let output = command.args(arguments).current_dir(folder).output();
    let output = output.map_err(|error| format!("cannot run {program}: {error}"))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let said = String::from_utf8_lossy(&output.stderr);
    Err(format!("{program} failed: {}", said.trim()))
}

#[cfg(test)]
mod tests {
    use super::{PINNED, pinned, sum_of, version};
    use std::path::Path;

    #[test]
    fn every_system_that_ci_uses_has_a_pinned_program_of_the_same_version() {
        let systems = [
            ("linux", "x86_64"),
            ("windows", "x86_64"),
            ("macos", "aarch64"),
        ];
        let archives = systems.map(|(os, arch)| pinned(PINNED, os, arch).unwrap().1);
        assert!(
            archives
                .iter()
                .all(|one| version(one) == version(archives[0]))
        );
        assert_eq!(pinned(PINNED, "plan9", "x86_64"), None);
    }

    #[test]
    fn the_hash_is_the_one_of_the_file() {
        let folder = std::env::temp_dir().join(format!("alkanet-sum-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("file"), "abc").unwrap();
        let sum = sum_of(&folder, "file").unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        // The example in FIPS 180-2.
        assert_eq!(
            sum,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert!(sum_of(Path::new("."), "no such file").is_err());
    }
}
