// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! `cargo xtask hooks` in a scratch clone, with a fake global Git config. It must change only the
//! clone: the global hooks folder and the global config keep their bytes.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const NAMES: [&str; 3] = ["pre-commit", "commit-msg", "pre-push"];

/// Tells apart the scratch folders of tests that start in the same clock tick of one process.
static NEXT: AtomicUsize = AtomicUsize::new(0);

/// A temporary folder with a clone and a fake global config. Removed when dropped.
struct Scratch {
    root: PathBuf,
}

impl Scratch {
    fn new(global_hooks: bool) -> Scratch {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("the scratch clone works")
            .as_nanos();
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("xtask-hooks-{}-{nanos}-{n}", std::process::id()));
        fs::create_dir(&root).expect("the scratch folder is new");
        fs::create_dir(root.join("clone")).expect("the scratch clone works");
        let mut config = String::new();
        if global_hooks {
            fs::create_dir_all(root.join("global-hooks")).expect("the scratch clone works");
            fs::write(
                root.join("global-hooks/pre-commit"),
                "#!/bin/sh\necho global-ran >> \"$(dirname \"$0\")/../ran.log\"\n[ -f \"$(dirname \"$0\")/../fail\" ] && exit 7\nexit 0\n",
            )
            .expect("the scratch clone works");
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(
                    root.join("global-hooks/pre-commit"),
                    fs::Permissions::from_mode(0o755),
                )
                .expect("the scratch clone works");
            }
            let path = slashed(&root.join("global-hooks"));
            config = format!("[core]\n\thooksPath = {path}\n");
        }
        fs::write(root.join("global.config"), config).expect("the scratch clone works");
        let scratch = Scratch { root };
        let output = scratch.git(&["init", "--quiet"]);
        assert!(
            output.status.success(),
            "git init failed: {}\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
        scratch
    }

    fn clone(&self) -> PathBuf {
        self.root.join("clone")
    }

    /// Runs a program in the clone, with nothing of the Git setup of the machine or of a hook.
    fn run(&self, program: &str, args: &[&str]) -> Output {
        let mut command = Command::new(program);
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("GIT_") {
                command.env_remove(name);
            }
        }
        command
            .args(args)
            .current_dir(self.clone())
            .env("GIT_CONFIG_GLOBAL", self.root.join("global.config"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("PATH", self.path())
            .output()
            .expect("the scratch clone works")
    }

    /// The usual PATH, after `<root>/bin`, where a test may put a fake `cargo`.
    fn path(&self) -> std::ffi::OsString {
        let mut folders = vec![self.root.join("bin")];
        folders.extend(std::env::split_paths(
            &std::env::var_os("PATH").unwrap_or_default(),
        ));
        std::env::join_paths(folders).expect("the scratch clone works")
    }

    fn git(&self, args: &[&str]) -> Output {
        self.run("git", args)
    }

    fn hooks(&self, args: &[&str]) -> Output {
        let mut all = vec!["hooks"];
        all.extend_from_slice(args);
        self.run(env!("CARGO_BIN_EXE_xtask"), &all)
    }

    /// Every file below a folder with its bytes, and the global config.
    fn snapshot(&self) -> Vec<(PathBuf, Vec<u8>)> {
        let mut found = vec![(
            PathBuf::from("global.config"),
            read(&self.root.join("global.config")),
        )];
        if let Ok(entries) = fs::read_dir(self.root.join("global-hooks")) {
            for entry in entries {
                let path = entry.expect("the scratch clone works").path();
                found.push((path.clone(), read(&path)));
            }
        }
        found.sort();
        found
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// The way the fake config writes a path, and Git prints it back.
fn slashed(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

fn read(path: &Path) -> Vec<u8> {
    fs::read(path).expect("the scratch clone works")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[cfg(unix)]
fn executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path)
        .expect("the scratch clone works")
        .permissions()
        .mode()
        & 0o111
        != 0
}

#[cfg(not(unix))]
fn executable(path: &Path) -> bool {
    path.is_file()
}

#[test]
fn hooks_stay_in_the_clone_and_leave_global_hooks_alone() {
    let scratch = Scratch::new(true);
    let before = scratch.snapshot();
    let first = scratch.hooks(&[]);
    assert!(first.status.success(), "{}", stderr(&first));
    assert!(
        stderr(&first).contains(&slashed(&scratch.root.join("global-hooks"))),
        "the command does not name the global hooks that stop running: {}",
        stderr(&first)
    );
    assert_eq!(
        scratch.snapshot(),
        before,
        "the global hooks or config changed"
    );
    let runs = scratch.git(&["rev-parse", "--path-format=absolute", "--git-path", "hooks"]);
    let runs = PathBuf::from(String::from_utf8_lossy(&runs.stdout).trim());
    let hooks = scratch.clone().join(".git/hooks");
    assert_eq!(
        runs.canonicalize().expect("the scratch clone works"),
        hooks.canonicalize().expect("the scratch clone works")
    );
    let written: Vec<Vec<u8>> = NAMES.iter().map(|name| read(&hooks.join(name))).collect();
    assert!(NAMES.iter().all(|name| executable(&hooks.join(name))));
    let second = scratch.hooks(&[]);
    assert!(second.status.success(), "{}", stderr(&second));
    let again: Vec<Vec<u8>> = NAMES.iter().map(|name| read(&hooks.join(name))).collect();
    assert_eq!(written, again, "a second run changed the hooks");
    assert_eq!(
        scratch.snapshot(),
        before,
        "a second run changed the global hooks or config"
    );
}

#[test]
fn a_hook_that_xtask_did_not_write_is_kept() {
    let scratch = Scratch::new(false);
    let hook = scratch.clone().join(".git/hooks/pre-push");
    fs::create_dir_all(hook.parent().expect("the scratch clone works"))
        .expect("the scratch clone works");
    fs::write(&hook, "#!/bin/sh\necho mine\n").expect("the scratch clone works");
    let refused = scratch.hooks(&[]);
    assert!(!refused.status.success());
    assert!(
        stderr(&refused).contains("pre-push"),
        "{}",
        stderr(&refused)
    );
    assert_eq!(read(&hook), b"#!/bin/sh\necho mine\n");
    let forced = scratch.hooks(&["--force"]);
    assert!(forced.status.success(), "{}", stderr(&forced));
    assert_eq!(read(&hook.with_extension("old")), b"#!/bin/sh\necho mine\n");
    assert!(String::from_utf8_lossy(&read(&hook)).contains("cargo xtask gate push"));
}

/// Git runs the hooks of the clone with `git hook run`; the global hook must run first.
#[cfg(unix)]
#[test]
fn the_global_hook_runs_first_and_can_stop_the_commit() {
    let scratch = Scratch::new(true);
    assert!(scratch.hooks(&[]).status.success());
    let log = scratch.root.join("ran.log");
    // The global hook ran and passed; the project check then fails here only because the
    // scratch clone has no `cargo xtask` to run. What counts: the global hook ran first.
    let _ = scratch.git(&["hook", "run", "pre-commit"]);
    assert_eq!(
        String::from_utf8_lossy(&read(&log)),
        "global-ran\n",
        "the global hook did not run"
    );
    fs::write(scratch.root.join("fail"), "").expect("the scratch clone works");
    let blocked = scratch.git(&["hook", "run", "pre-commit"]);
    assert_eq!(blocked.status.code(), Some(7), "{}", stderr(&blocked));
    assert_eq!(
        String::from_utf8_lossy(&read(&log)),
        "global-ran\nglobal-ran\n"
    );
    assert!(
        !stderr(&blocked).contains("xtask"),
        "the project check ran after a failing global hook"
    );
}

/// Writes an executable script.
#[cfg(unix)]
fn script(path: &Path, text: &str) {
    use std::os::unix::fs::PermissionsExt;
    fs::create_dir_all(path.parent().expect("the scratch clone works"))
        .expect("the scratch clone works");
    fs::write(path, text).expect("the scratch clone works");
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("the scratch clone works");
}

/// Some global hooks call the hook of the repository they run in. That must not loop forever, and
/// the project check must run exactly once.
#[cfg(unix)]
#[test]
fn a_global_hook_that_calls_the_clone_hook_does_not_loop() {
    let scratch = Scratch::new(true);
    assert!(scratch.hooks(&[]).status.success());
    let log = scratch.root.join("ran.log");
    script(
        &scratch.root.join("global-hooks/pre-commit"),
        "#!/bin/sh\necho global-ran >> \"$(dirname \"$0\")/../ran.log\"\n\
         exec \"$(git rev-parse --git-path hooks)/pre-commit\" \"$@\"\n",
    );
    script(
        &scratch.root.join("bin/cargo"),
        &format!(
            "#!/bin/sh\necho \"project-ran $*\" >> '{}'\n",
            log.display()
        ),
    );
    let ran = scratch.git(&["hook", "run", "pre-commit"]);
    assert!(ran.status.success(), "{}", stderr(&ran));
    assert_eq!(
        String::from_utf8_lossy(&read(&log)),
        "global-ran\nproject-ran xtask gate commit\n",
        "each check must run exactly once"
    );
}
