// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! `cargo xtask hooks`: writes the Git hooks into this clone, and nowhere else. It never changes the
//! global or system config of Git. The hooks run the global hook of the same name first, then only
//! call `cargo xtask` (ADR-0002).

pub mod check;

use check::{FileState, file_state, same_folder};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The hooks, by name. Their files in `xtask/hooks/` are what the ADR-0002 and ADR-0050 tests read.
pub const HOOKS: [(&str, &str); 3] = [
    ("pre-commit", include_str!("../../hooks/pre-commit")),
    ("commit-msg", include_str!("../../hooks/commit-msg")),
    ("pre-push", include_str!("../../hooks/pre-push")),
];

/// Every hook written by xtask has this line, so xtask knows its own files.
pub const MARKER: &str = "# Written by `cargo xtask hooks`.";

/// Writes the three hooks into `<git common dir>/hooks`, and points Git there if another path wins.
pub fn install(force: bool) -> Result<(), String> {
    let folder = PathBuf::from(git(&[
        "rev-parse",
        "--path-format=absolute",
        "--git-common-dir",
    ])?)
    .join("hooks");
    let foreign = foreign_hooks(&folder);
    if !foreign.is_empty() && !force {
        return Err(format!(
            "Not overwriting hooks that xtask did not write: {}.\nMove them away, or run \
             `cargo xtask hooks --force` to keep them as <name>.old.",
            foreign.join(", ")
        ));
    }
    point_git_to(&folder)?;
    std::fs::create_dir_all(&folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    for name in foreign {
        keep_old(&folder.join(name))?;
    }
    for (name, text) in HOOKS {
        write_hook(&folder.join(name), text)?;
    }
    eprintln!("The hooks are in {}.", folder.display());
    say_which_global_hooks_are_chained(&folder);
    Ok(())
}

fn foreign_hooks(folder: &Path) -> Vec<&'static str> {
    HOOKS
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| file_state(&folder.join(name)) == FileState::Foreign)
        .collect()
}

/// Sets the local `core.hooksPath` only when another level would win. Changes no other config.
fn point_git_to(folder: &Path) -> Result<(), String> {
    if same_folder(&git_runs_hooks_from()?, folder) {
        return Ok(());
    }
    let path = folder.to_string_lossy().replace('\\', "/");
    git(&["config", "--local", "core.hooksPath", &path])?;
    let runs = git_runs_hooks_from()?;
    if same_folder(&runs, folder) {
        eprintln!("Set the local core.hooksPath of this clone to {path}.");
        return Ok(());
    }
    Err(format!(
        "Git still runs hooks from {}, maybe because of a worktree config or GIT_CONFIG_* \
         variables. Remove that setting and run `cargo xtask hooks` again.",
        runs.display()
    ))
}

fn git_runs_hooks_from() -> Result<PathBuf, String> {
    git(&["rev-parse", "--path-format=absolute", "--git-path", "hooks"]).map(PathBuf::from)
}

fn keep_old(path: &Path) -> Result<(), String> {
    let old = path.with_extension("old");
    if old.exists() {
        return Err(format!(
            "{} already exists. Move it away, then run `cargo xtask hooks --force` again.",
            old.display()
        ));
    }
    std::fs::rename(path, &old).map_err(|error| format!("{}: {error}", path.display()))?;
    eprintln!("Kept the old hook as {}.", old.display());
    Ok(())
}

fn write_hook(path: &Path, text: &str) -> Result<(), String> {
    let text = text.replace("\r\n", "\n");
    std::fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))?;
    make_executable(path)
}

#[cfg(unix)]
fn make_executable(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
        .map_err(|error| format!("{}: {error}", path.display()))
}

/// Git for Windows runs hooks with its own `sh`; there are no mode bits to set.
#[cfg(not(unix))]
#[allow(clippy::unnecessary_wraps, reason = "the same signature as on Unix")]
fn make_executable(_path: &Path) -> Result<(), String> {
    Ok(())
}

/// The person's own hooks still run in this clone: each hook of this clone runs the global hook of the
/// same name first (see `xtask/hooks/`), and then the project check. Like the hooks, this takes the
/// global `core.hooksPath`, else the system one, and names only that folder.
fn say_which_global_hooks_are_chained(folder: &Path) {
    for level in ["--global", "--system"] {
        let Ok(path) = git(&["config", level, "--type=path", "--get", "core.hooksPath"]) else {
            continue;
        };
        if path.is_empty() {
            continue;
        }
        let path = Path::new(&path);
        if path.is_dir() && !same_folder(path, folder) {
            eprintln!(
                "The hooks in {} (core.hooksPath of {}) are unchanged. In this clone they run \
                 first, then the checks of this project.",
                path.display(),
                level.trim_start_matches('-')
            );
        }
        return;
    }
}

/// Runs Git and returns what it printed, without the line end.
pub fn git(args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .args(args)
        .output()
        .map_err(|error| format!("cannot run git: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "> git {}\n{}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::{HOOKS, MARKER};

    #[test]
    fn hooks_only_call_the_gate() {
        let expected = [
            "cargo xtask gate commit",
            "cargo xtask commit-msg \"$1\"",
            "cargo xtask gate push",
        ];
        for ((name, text), command) in HOOKS.iter().zip(expected) {
            assert!(text.starts_with("#!/bin/sh\n"), "{name} is not a sh script");
            assert!(text.contains(MARKER), "{name} lacks the marker");
            assert!(
                text.lines().any(|line| line == command),
                "{name} lacks {command}"
            );
        }
    }
}
