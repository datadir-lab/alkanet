// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Remembers, outside CI, which steps passed on exactly these files, so that the next try skips them. See ADR-0074.

use super::steps::Step;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

/// Where the passes are kept, one empty file for each.
pub const FOLDER: &str = "target/gate/passed";
/// Older passes are deleted.
const KEEP: Duration = Duration::from_hours(24 * 7);

/// Each look at the files gets its own scratch index, because steps run at the same time.
static SCRATCH: AtomicUsize = AtomicUsize::new(0);

/// The passes of one gate, for the commit and the files as they are now.
#[derive(Debug)]
pub struct Record {
    repository: PathBuf,
    gate: String,
    key: String,
}

impl Record {
    /// Nothing in CI, which always runs everything. Nothing either when Git cannot say what the files are.
    pub fn open(repository: &Path, gate: &str, in_ci: bool) -> Option<Self> {
        if in_ci {
            return None;
        }
        let key = key(repository)?;
        forget_old(&repository.join(FOLDER));
        let (repository, gate) = (repository.to_owned(), gate.to_owned());
        Some(Self {
            repository,
            gate,
            key,
        })
    }

    /// Whether this step passed before, on the same commit with the same files.
    pub fn passed(&self, step: Step) -> bool {
        self.file(step).is_file()
    }

    /// Writes down a pass at once, so that a gate that is stopped keeps it. A file changed while the step ran
    /// means the step may not have seen it, so nothing is written then.
    pub fn keep(&self, step: Step) {
        if key(&self.repository).as_deref() != Some(self.key.as_str()) {
            return;
        }
        let file = self.file(step);
        if let Some(folder) = file.parent() {
            let _ = fs::create_dir_all(folder);
        }
        let _ = fs::write(file, "");
    }

    fn file(&self, step: Step) -> PathBuf {
        let name = format!("{}-{step:?}-{}", self.gate, self.key);
        self.repository.join(FOLDER).join(name)
    }
}

/// The commit and a tree of every file that Git does not ignore, tracked or not, changed or not.
fn key(repository: &Path) -> Option<String> {
    let head = git(repository, &["rev-parse", "HEAD"], None)?;
    let index = git(repository, &["rev-parse", "--git-path", "index"], None)?;
    let scratch_folder = repository.join("target/gate");
    fs::create_dir_all(&scratch_folder).ok()?;
    let number = SCRATCH.fetch_add(1, Ordering::Relaxed);
    let scratch = scratch_folder.join(format!("index-{}-{number}", std::process::id()));
    // A copy of the real index lets Git skip files whose time and size did not change.
    let _ = fs::copy(repository.join(index), &scratch);
    let tree = git(repository, &["add", "--all"], Some(&scratch))
        .and_then(|_| git(repository, &["write-tree"], Some(&scratch)));
    let _ = fs::remove_file(&scratch);
    Some(format!("{head}-{}", tree?))
}

fn git(repository: &Path, args: &[&str], index: Option<&Path>) -> Option<String> {
    let mut command = Command::new("git");
    command.args(args).current_dir(repository);
    // A Git hook sets these for its own repository. The folder alone says which repository is meant.
    for name in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_COMMON_DIR",
        "GIT_PREFIX",
    ] {
        command.env_remove(name);
    }
    if let Some(index) = index {
        command.env("GIT_INDEX_FILE", index);
    }
    let output = command.output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    output.status.success().then(|| text.trim().to_owned())
}

fn forget_old(folder: &Path) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    let now = SystemTime::now();
    for entry in entries.flatten() {
        let changed = entry.metadata().and_then(|data| data.modified());
        let age = changed.ok().and_then(|time| now.duration_since(time).ok());
        if age.is_some_and(|age| age > KEEP) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::{Record, Step, git};
    use std::fs;
    use std::path::{Path, PathBuf};

    /// A fresh repository with one commit, in a folder of its own.
    pub fn scratch_repository(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("alkanet-gate-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        run(&folder, &["init", "--quiet"]);
        fs::write(folder.join(".gitignore"), "/target/\nignored.txt\n").unwrap();
        fs::write(folder.join("a.txt"), "one").unwrap();
        commit(&folder);
        folder
    }

    fn run(folder: &Path, args: &[&str]) {
        assert!(git(folder, args, None).is_some(), "git {args:?}");
    }

    fn commit(folder: &Path) {
        run(folder, &["add", "--all"]);
        let who = [
            "-c",
            "user.name=Gate",
            "-c",
            "user.email=gate@example.invalid",
        ];
        let message = [
            "commit",
            "--quiet",
            "--no-verify",
            "--allow-empty",
            "-m",
            "test: a commit",
        ];
        run(folder, &[&who[..], &message[..]].concat());
    }

    fn passed_after(folder: &Path, change: impl FnOnce()) -> bool {
        Record::open(folder, "push", false)
            .unwrap()
            .keep(Step::Format);
        change();
        Record::open(folder, "push", false)
            .unwrap()
            .passed(Step::Format)
    }

    #[test]
    fn a_pass_on_the_same_files_is_remembered() {
        let folder = scratch_repository("same");
        assert!(passed_after(&folder, || {}));
        let ignored = || fs::write(folder.join("ignored.txt"), "x").unwrap();
        assert!(passed_after(&folder, ignored), "ignored files do not count");
        let other_gate = Record::open(&folder, "checks", false).unwrap();
        assert!(
            !other_gate.passed(Step::Format),
            "each gate has its own passes"
        );
        let other_step = Record::open(&folder, "push", false).unwrap();
        assert!(
            !other_step.passed(Step::Lint),
            "each step has its own passes"
        );
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn any_change_runs_the_step_again() {
        let folder = scratch_repository("changed");
        let byte = || fs::write(folder.join("a.txt"), "onE").unwrap();
        assert!(!passed_after(&folder, byte), "one changed byte");
        let untracked = || fs::write(folder.join("new.txt"), "").unwrap();
        assert!(!passed_after(&folder, untracked), "a new untracked file");
        let head = || commit(&folder);
        assert!(!passed_after(&folder, head), "another commit");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn ci_ignores_the_record() {
        let folder = scratch_repository("ci");
        Record::open(&folder, "push", false)
            .unwrap()
            .keep(Step::Format);
        assert!(Record::open(&folder, "push", true).is_none());
        fs::remove_dir_all(folder).unwrap();
    }
}
