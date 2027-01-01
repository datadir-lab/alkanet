// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Finds and reads files in the repository.

use std::fs;
use std::path::{Path, PathBuf};

/// The repository root.
#[must_use]
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Reads a file below the repository root.
///
/// # Panics
/// If the file cannot be read.
#[must_use]
pub fn read(path: &str) -> String {
    let path = root().join(path);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// Finds files below `directory` whose name ends with `suffix`, as (path, content).
///
/// # Panics
/// If nothing matches, so that a moved folder cannot turn a check into a no-op.
#[must_use]
pub fn files(directory: &str, suffix: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    collect(&root().join(directory), suffix, &mut found);
    assert!(!found.is_empty(), "no *{suffix} files in {directory}");
    found.sort();
    found
}

/// Folders below `src/` that contain a crate, with their manifests.
#[must_use]
pub fn crates() -> Vec<(String, String)> {
    let src = root().join("src");
    if !src.exists() {
        return Vec::new();
    }
    files("src", "Cargo.toml")
        .into_iter()
        .map(|(path, manifest)| {
            let folder = path
                .trim_start_matches("src/")
                .trim_end_matches("/Cargo.toml");
            (folder.to_owned(), manifest)
        })
        .collect()
}

fn collect(directory: &Path, suffix: &str, found: &mut Vec<(String, String)>) {
    let entries =
        fs::read_dir(directory).unwrap_or_else(|error| panic!("{}: {error}", directory.display()));
    for entry in entries {
        let path = entry.expect("readable directory entry").path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if path.is_dir() {
            if name != "target" && !name.starts_with('.') {
                collect(&path, suffix, found);
            }
        } else if name.ends_with(suffix) {
            let content = fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
            found.push((relative(&path), content));
        }
    }
}

/// The path below the repository root, with forward slashes on every system.
fn relative(path: &Path) -> String {
    let path = path.strip_prefix(root()).unwrap_or(path);
    let path = path.display().to_string().replace('\\', "/");
    path.trim_start_matches("./").to_owned()
}

#[cfg(test)]
mod tests {
    use super::files;

    #[test]
    fn paths_are_relative() {
        let found = files(".", "rust-toolchain.toml");
        assert_eq!(found[0].0, "rust-toolchain.toml");
    }

    #[test]
    #[should_panic(expected = "no *.nothing files")]
    fn an_empty_search_fails() {
        let _ = files("docs", ".nothing");
    }
}
