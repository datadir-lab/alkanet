// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Gets the official Tor program, for the plugin and for the tests in `tests/tor`. See ADR-0028 and ADR-0029.
//!
//! Nothing is unpacked before its hash is the one in `plugins/tor/tor.sha256`.

pub mod release;

use std::env::consts::{ARCH, OS};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const PINNED: &str = include_str!("../../../plugins/tor/tor.sha256");
/// What the app accepts.
const ACCEPTED: &str = include_str!("../../../src/routes/adapters/tor/programs.sha256");
const SOURCE: &str = "https://dist.torproject.org/torbrowser";
const FOLDER: &str = "target/tor";

/// Prints the folder with the program.
pub fn fetch() -> Result<(), String> {
    println!("{}", packed()?.display());
    Ok(())
}

/// Puts the plugin next to an app, where the app looks for it.
pub fn install(folder: &str) -> Result<(), String> {
    let from = packed()?;
    let to = Path::new(folder).join("plugins").join("tor");
    let copy = || {
        if to.exists() {
            fs::remove_dir_all(&to)?;
        }
        fs::create_dir_all(&to)?;
        for file in fs::read_dir(&from)? {
            let file = file?;
            fs::copy(file.path(), to.join(file.file_name()))?;
        }
        Ok::<_, std::io::Error>(())
    };
    copy().map_err(|error| format!("{}: {error}", to.display()))?;
    println!("{}", to.display());
    Ok(())
}

/// The folder with exactly the files that the app accepts. Downloads them the first time.
fn packed() -> Result<PathBuf, String> {
    let (sum, archive) = pinned(PINNED, OS, ARCH)
        .ok_or_else(|| format!("No Tor is pinned for {OS} on {ARCH}, see plugins/tor/README.md"))?;
    let folder = Path::new(FOLDER);
    fs::create_dir_all(folder).map_err(|error| format!("{FOLDER}: {error}"))?;
    if !matches!(sum_of(folder, archive), Ok(found) if found == sum) {
        let source = format!("{SOURCE}/{}/{archive}", version(archive));
        download(folder, &source, archive)?;
        let found = sum_of(folder, archive)?;
        if found != sum {
            let _ = fs::remove_file(folder.join(archive));
            return Err(format!("{archive} has the hash {found}, expected {sum}"));
        }
    }
    let packed = folder.join(format!("plugin-{}", &sum[..16]));
    if !packed.exists() {
        unpack(folder, archive, &packed).map_err(|error| format!("{archive}: {error}"))?;
    }
    fs::canonicalize(packed).map_err(|error| error.to_string())
}

/// Takes only the files that the app accepts, and moves them at the end, so that an interrupted run leaves nothing
/// half done.
fn unpack(folder: &Path, archive: &str, to: &Path) -> Result<(), String> {
    let (all, some) = (folder.join("all"), folder.join("some"));
    for one in [&all, &some] {
        let _ = fs::remove_dir_all(one);
        fs::create_dir_all(one).map_err(|error| error.to_string())?;
    }
    run(folder, "tar", &["-xzf", archive, "-C", "all", "tor"])?;
    for name in accepted(ACCEPTED, OS, ARCH) {
        fs::rename(all.join("tor").join(name), some.join(name))
            .map_err(|error| format!("{name}: {error}"))?;
    }
    fs::rename(&some, to).map_err(|error| error.to_string())
}

fn accepted<'a>(list: &'a str, os: &str, arch: &str) -> Vec<&'a str> {
    let folder = format!("  {os}-{arch}/");
    let names = list.lines().filter_map(|line| line.split_once(&folder));
    names.map(|(_, name)| name).collect()
}

fn download(folder: &Path, source: &str, to: &str) -> Result<(), String> {
    let options = "--fail --silent --show-error --location --retry 3 --max-time 300 --output";
    let arguments: Vec<&str> = options.split(' ').chain([to, source]).collect();
    run(folder, "curl", &arguments).map(drop)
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
    use super::{ACCEPTED, PINNED, accepted, pinned, sum_of, version};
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
        for (os, arch) in systems {
            assert!(
                !accepted(ACCEPTED, os, arch).is_empty(),
                "the app accepts it"
            );
        }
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
