// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Finds which crates a change can affect. Whenever that is not clear, it is all of them. See ADR-0033.

use std::collections::BTreeSet;
use std::fmt::{self, Display, Formatter};
use std::fs;
use std::path::Path;
use std::process::Command;

/// These read the whole repository, so they always run.
const ALWAYS: [&str; 2] = ["tests/architecture", "xtask"];

/// A member of the workspace.
#[derive(Debug, Default)]
struct Member {
    folder: String,
    name: String,
    /// Its manifest and sources. Tests also start programs of other crates by name, which Cargo does not know.
    text: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Affected {
    Everything(&'static str),
    /// Folders of crates, besides those that always run.
    Only(BTreeSet<String>),
}

impl Affected {
    pub fn find(gate: &str, in_ci: bool) -> Self {
        let event = std::env::var("GITHUB_EVENT_NAME").unwrap_or_default();
        if gate == "all" {
            return Self::Everything("asked for");
        }
        if in_ci && event != "pull_request" {
            return Self::Everything("not a pull request");
        }
        let (Some(changed), Some(members)) = (changed(in_ci), members()) else {
            return Self::Everything("cannot tell what changed");
        };
        select(&changed, &members)
    }

    pub fn includes(&self, folder: &Path) -> bool {
        match self {
            Self::Everything(_) => true,
            Self::Only(folders) => {
                let mut folders = folders.iter().map(String::as_str).chain(ALWAYS);
                folders.any(|known| folder.ends_with(known))
            }
        }
    }

    /// The names of the crates that a change can affect and those that always run, or `None` for all crates.
    pub fn packages(&self) -> Option<Vec<String>> {
        let Self::Only(folders) = self else {
            return None;
        };
        let folders = folders.iter().map(String::as_str).chain(ALWAYS);
        folders
            .map(|folder| member(folder).map(|found| found.name))
            .collect()
    }

    pub fn no_code(&self) -> bool {
        matches!(self, Self::Only(folders) if folders.is_empty())
    }
}

impl Display for Affected {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Everything(why) => write!(formatter, "Testing everything: {why}"),
            Self::Only(folders) if folders.is_empty() => {
                write!(formatter, "Only documents changed")
            }
            Self::Only(folders) => {
                let folders: Vec<_> = folders.iter().map(String::as_str).collect();
                write!(
                    formatter,
                    "Testing what can be affected: {}",
                    folders.join(", ")
                )
            }
        }
    }
}

fn select(changed: &[String], members: &[Member]) -> Affected {
    if changed.is_empty() {
        return Affected::Everything("nothing changed");
    }
    let mut found = BTreeSet::new();
    for path in changed.iter().filter(|path| !is_document(path)) {
        let owner = members
            .iter()
            .find(|member| path.starts_with(&format!("{}/", member.folder)));
        match owner {
            Some(member) if member.folder == "tests/architecture" => {}
            Some(member) if member.folder != "xtask" => {
                found.insert(member.folder.clone());
            }
            _ => return Affected::Everything("a file that everything depends on changed"),
        }
    }
    Affected::Only(with_users(found, members))
}

fn is_document(path: &str) -> bool {
    let is_markdown = Path::new(path).extension().is_some_and(|end| end == "md");
    is_markdown || path.starts_with("docs/") || path == "LICENSE" || path == "DCO"
}

/// Adds the crates that use the found ones, and those that use them, and so on.
fn with_users(mut found: BTreeSet<String>, members: &[Member]) -> BTreeSet<String> {
    loop {
        let names = members
            .iter()
            .filter(|member| found.contains(&member.folder));
        let names: Vec<_> = names.map(|member| member.name.as_str()).collect();
        let users = members
            .iter()
            .filter(|member| names.iter().any(|name| mentions(&member.text, name)));
        let before = found.len();
        let users: Vec<_> = users.map(|member| member.folder.clone()).collect();
        found.extend(users);
        if found.len() == before {
            return found;
        }
    }
}

/// As a dependency at the start of a line, or as a text in quotes.
fn mentions(text: &str, name: &str) -> bool {
    text.contains(&format!("\n{name}.workspace"))
        || text.contains(&format!("\n{name} ="))
        || text.contains(&format!("\"{name}\""))
}

/// The files that differ from `main`, including those that are not committed. In CI, the first parent is `main`.
fn changed(in_ci: bool) -> Option<Vec<String>> {
    let base = if in_ci {
        "HEAD^1".to_owned()
    } else {
        git(&["merge-base", "origin/main", "HEAD"])?
            .trim()
            .to_owned()
    };
    let mut paths = git(&["diff", "--name-only", "--no-renames", &base])?;
    paths.push_str(&git(&["ls-files", "--others", "--exclude-standard"])?);
    Some(paths.lines().map(str::to_owned).collect())
}

fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    output.status.success().then_some(text)
}

fn members() -> Option<Vec<Member>> {
    let workspace = fs::read_to_string("Cargo.toml").ok()?;
    let (_, list) = workspace.split_once("members = [")?;
    let (list, _) = list.split_once(']')?;
    let folders = list.split(',').map(|entry| entry.trim().trim_matches('"'));
    folders
        .filter(|folder| !folder.is_empty())
        .map(member)
        .collect()
}

fn member(folder: &str) -> Option<Member> {
    let manifest = fs::read_to_string(format!("{folder}/Cargo.toml")).ok()?;
    let (_, name) = manifest.split_once("name = \"")?;
    let name = name.split_once('"')?.0.to_owned();
    let mut text = manifest;
    append_sources(Path::new(folder), &mut text)?;
    let folder = folder.to_owned();
    Some(Member { folder, name, text })
}

fn append_sources(folder: &Path, text: &mut String) -> Option<()> {
    for entry in fs::read_dir(folder).ok()? {
        let path = entry.ok()?.path();
        if path.is_dir() {
            append_sources(&path, text)?;
        } else if path.extension().is_some_and(|end| end == "rs") {
            text.push_str(&fs::read_to_string(path).ok()?);
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::{Affected, Member, member, select};
    use std::path::Path;

    fn workspace() -> Vec<Member> {
        let member = |folder: &str, name: &str, text: &str| Member {
            folder: folder.to_owned(),
            name: name.to_owned(),
            text: format!("[package]\nname = \"{name}\"\n{text}"),
        };
        vec![
            member("src/a/core", "a-core", ""),
            member("src/a/core-extra", "a-core-extra", ""),
            member("src/apps/cli", "cli", "a-core.workspace = true\n"),
            member("tests/e2e", "e2e", "run(\"cli\")"),
            member("tests/architecture", "architecture", ""),
            member("xtask", "xtask", ""),
        ]
    }

    fn selected(changed: &[&str]) -> Option<Vec<String>> {
        let changed: Vec<_> = changed.iter().map(|&path| path.to_owned()).collect();
        match select(&changed, &workspace()) {
            Affected::Everything(_) => None,
            Affected::Only(folders) => Some(folders.into_iter().collect()),
        }
    }

    #[test]
    fn a_change_selects_everything_that_uses_it() {
        let expected = ["src/a/core", "src/apps/cli", "tests/e2e"].map(str::to_owned);
        assert_eq!(
            selected(&["src/a/core/src/lib.rs"]),
            Some(expected.to_vec())
        );
        let expected = Some(vec!["src/a/core-extra".to_owned()]);
        assert_eq!(
            selected(&["src/a/core-extra/src/lib.rs", "README.md"]),
            expected
        );
    }

    #[test]
    fn an_unclear_change_selects_everything() {
        for path in [
            "Cargo.lock",
            "Cargo.toml",
            ".github/workflows/ci.yml",
            "xtask/src/main.rs",
            "plugins/tor/pins.txt",
            "src/new/file.rs",
        ] {
            assert_eq!(selected(&["docs/a.md", path]), None, "{path}");
        }
        assert_eq!(selected(&[]), None, "nothing changed");
    }

    #[test]
    fn documents_only_need_the_tests_that_always_run() {
        let affected = select(&["docs/a.md".to_owned()], &workspace());
        assert!(affected.no_code());
        assert!(affected.includes(Path::new("/x/tests/architecture")));
        assert!(affected.includes(Path::new("/x/xtask")));
        assert!(!affected.includes(Path::new("/x/tests/e2e")));
    }

    #[test]
    fn lint_names_the_affected_crates() {
        std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/..")).unwrap();
        let folders = ["tests/e2e".to_owned()].into_iter().collect();
        let names = Affected::Only(folders).packages().unwrap();
        assert!(names.contains(&"xtask".to_owned()), "{names:?}");
        assert!(
            names.contains(&"architecture-tests".to_owned()),
            "{names:?}"
        );
        assert_eq!(names.len(), 3, "{names:?}");
        assert_eq!(Affected::Everything("asked for").packages(), None);
    }

    #[test]
    fn programs_that_tests_start_by_name_are_found() {
        std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/..")).unwrap();
        let folders = ["src/apps/relay", "src/apps/cli", "tests/e2e"];
        let members: Vec<_> = folders
            .iter()
            .map(|folder| member(folder).unwrap())
            .collect();
        for app in &folders[..2] {
            let affected = select(&[format!("{app}/src/main.rs")], &members);
            assert!(affected.includes(Path::new("tests/e2e")), "{app}");
        }
    }
}
