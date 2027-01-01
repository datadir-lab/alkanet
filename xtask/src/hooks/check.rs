// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Finds out whether Git would run the hooks of this clone. A local check cannot prove that a push
//! ran them; CI stays the authority. This only makes a missing setup visible.

use super::{HOOKS, MARKER};
use std::path::{Path, PathBuf};

/// What one hook file looks like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileState {
    Ours,
    Missing,
    NotExecutable,
    Foreign,
}

/// The folders Git uses for this clone, and the state of each hook.
#[derive(Debug)]
pub struct Observed {
    /// Where the hooks of this clone belong: `<git common dir>/hooks`.
    pub clone_hooks: PathBuf,
    /// Where Git runs hooks from, after every config level.
    pub git_runs: PathBuf,
    pub files: Vec<(&'static str, FileState)>,
}

/// Everything that stops Git from running the checks of this clone. Empty when all is well.
#[must_use]
pub fn hook_problems(observed: &Observed) -> Vec<String> {
    if !same_folder(&observed.clone_hooks, &observed.git_runs) {
        return vec![format!(
            "Git runs hooks from {}, not from {}.",
            observed.git_runs.display(),
            observed.clone_hooks.display()
        )];
    }
    observed
        .files
        .iter()
        .filter_map(|(name, state)| match state {
            FileState::Ours => None,
            FileState::Missing => Some(format!("The {name} hook is missing.")),
            FileState::NotExecutable => Some(format!("The {name} hook is not executable.")),
            FileState::Foreign => Some(format!("The {name} hook was not written by xtask.")),
        })
        .collect()
}

/// Looks at this clone with one `git rev-parse`. `None` when this is not a Git clone.
#[must_use]
pub fn observe() -> Option<Observed> {
    let output = super::git(&[
        "rev-parse",
        "--path-format=absolute",
        "--git-common-dir",
        "--git-path",
        "hooks",
    ])
    .ok()?;
    let mut lines = output.lines();
    let clone_hooks = Path::new(lines.next()?).join("hooks");
    let git_runs = PathBuf::from(lines.next()?);
    let files = HOOKS
        .iter()
        .map(|(name, _)| (*name, file_state(&git_runs.join(name))))
        .collect();
    Some(Observed {
        clone_hooks,
        git_runs,
        files,
    })
}

/// Warns, outside CI, when Git would not run the hooks of this clone.
pub fn warn() {
    let Some(observed) = observe() else {
        return;
    };
    let problems = hook_problems(&observed);
    if problems.is_empty() {
        return;
    }
    eprintln!("WARNING: Git would not run the checks of this clone before a commit or push.");
    for problem in problems {
        eprintln!("  {problem}");
    }
    eprintln!("  Run `cargo xtask hooks` to set them up.");
}

pub fn file_state(path: &Path) -> FileState {
    let Ok(text) = std::fs::read_to_string(path) else {
        return if path.exists() {
            FileState::Foreign
        } else {
            FileState::Missing
        };
    };
    if !text.contains(MARKER) {
        FileState::Foreign
    } else if is_executable(path) {
        FileState::Ours
    } else {
        FileState::NotExecutable
    }
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).is_ok_and(|meta| meta.permissions().mode() & 0o111 != 0)
}

/// Git for Windows runs a hook that exists.
#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

/// Compares two folders, also when one is written with a link or other separators.
pub fn same_folder(one: &Path, other: &Path) -> bool {
    let real = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    one == other || real(one) == real(other)
}

#[cfg(test)]
mod tests {
    use super::{FileState, Observed, hook_problems};
    use std::path::PathBuf;

    fn observed(git_runs: &str, files: [FileState; 3]) -> Observed {
        let names = ["pre-commit", "commit-msg", "pre-push"];
        Observed {
            clone_hooks: PathBuf::from("/clone/.git/hooks"),
            git_runs: PathBuf::from(git_runs),
            files: names.into_iter().zip(files).collect(),
        }
    }

    #[test]
    fn all_hooks_present_is_fine() {
        let all = observed("/clone/.git/hooks", [FileState::Ours; 3]);
        assert_eq!(hook_problems(&all), Vec::<String>::new());
    }

    #[test]
    fn one_missing_hook_is_named() {
        let files = [FileState::Ours, FileState::Missing, FileState::Ours];
        let problems = hook_problems(&observed("/clone/.git/hooks", files));
        assert_eq!(problems, ["The commit-msg hook is missing."]);
    }

    #[test]
    fn a_hooks_path_elsewhere_is_named() {
        let problems = hook_problems(&observed("/home/global-hooks", [FileState::Ours; 3]));
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("/home/global-hooks"));
    }

    #[test]
    fn foreign_and_not_executable_hooks_are_named() {
        let files = [
            FileState::Foreign,
            FileState::NotExecutable,
            FileState::Ours,
        ];
        let problems = hook_problems(&observed("/clone/.git/hooks", files));
        assert_eq!(problems.len(), 2);
    }
}
