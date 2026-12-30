// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Runs the measurements that normal tests skip, one at a time, and prints what they print (ADR-0033).
//!
//! They never run on a push. A person starts them, locally or from the Actions tab.

use std::path::Path;
use std::process::Command;

/// The test crate that holds the measurements, and its folder.
const PACKAGE: &str = "e2e-tests";
const FOLDER: &str = "tests/e2e/tests";
/// The test programs that only measure. A branch may have some of them, all or none.
const PROGRAMS: &[&str] = &["measurements", "picture_memory"];

pub fn run() -> Result<(), String> {
    let found: Vec<&str> = PROGRAMS
        .iter()
        .copied()
        .filter(|name| exists(Path::new(FOLDER), name))
        .collect();
    if found.is_empty() {
        println!("No measurements on this branch: none of {PROGRAMS:?} is in {FOLDER}.");
        return Ok(());
    }
    println!("Measuring: {}", found.join(", "));
    let status = Command::new("cargo")
        .args(arguments(&found))
        .status()
        .map_err(|error| format!("cannot run cargo: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("the measurements failed: {status}"))
    }
}

/// A test program is a file, or a folder with `main.rs`.
fn exists(folder: &Path, name: &str) -> bool {
    folder.join(format!("{name}.rs")).is_file() || folder.join(name).join("main.rs").is_file()
}

/// One Cargo command for all of them. The measurements run one after the other, so they do not disturb each other.
fn arguments(programs: &[&str]) -> Vec<String> {
    let mut arguments: Vec<String> = ["test", "--locked", "--release", "--package", PACKAGE]
        .map(str::to_owned)
        .to_vec();
    for program in programs {
        arguments.push("--test".to_owned());
        arguments.push((*program).to_owned());
    }
    let rest = ["--", "--ignored", "--nocapture", "--test-threads", "1"];
    arguments.extend(rest.map(str::to_owned));
    arguments
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measurements_run_alone_in_release_with_their_output() {
        assert_eq!(
            arguments(&["measurements", "picture_memory"]).join(" "),
            "test --locked --release --package e2e-tests --test measurements --test picture_memory \
             -- --ignored --nocapture --test-threads 1"
        );
    }

    #[test]
    fn only_measurements_on_the_branch_are_run() {
        let folder = std::env::temp_dir().join(format!("xtask-measure-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("picture_memory")).unwrap();
        std::fs::write(folder.join("measurements.rs"), "").unwrap();
        let found: Vec<_> = PROGRAMS
            .iter()
            .filter(|name| exists(&folder, name))
            .collect();
        std::fs::write(folder.join("picture_memory").join("main.rs"), "").unwrap();
        let later: Vec<_> = PROGRAMS
            .iter()
            .filter(|name| exists(&folder, name))
            .collect();
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(found, [&"measurements"]);
        assert_eq!(later, [&"measurements", &"picture_memory"]);
    }
}
