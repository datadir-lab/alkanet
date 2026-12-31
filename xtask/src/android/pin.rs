// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The Rune of the screens, its Kotlin host and its build tool all come from one commit (ADR-0018).

pub const RUNE: &str = "https://github.com/anomalyco/rune";

/// The commit of Rune in the root `Cargo.toml`.
pub fn pinned(manifest: &str) -> Result<String, String> {
    let (_, section) = manifest
        .split_once("[workspace.dependencies.rune]")
        .ok_or("the root Cargo.toml has no section for Rune")?;
    let section = section.split("\n[").next().unwrap_or_default();
    let rev = section
        .lines()
        .find_map(|line| line.trim().strip_prefix("rev = \""))
        .and_then(|rest| rest.strip_suffix('"'))
        .ok_or("the section for Rune has no `rev`")?;
    if rev.len() == 40 && rev.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        Ok(rev.to_owned())
    } else {
        Err(format!("`{rev}` is not a whole commit"))
    }
}

/// Rune crates in `Cargo.lock` from another commit.
pub fn lock(lockfile: &str, rev: &str) -> Vec<String> {
    let source = format!("git+{RUNE}");
    let mut problems = Vec::new();
    let mut found = false;
    for line in lockfile.lines() {
        let Some(rest) = line.strip_prefix("source = \"") else {
            continue;
        };
        if !rest.starts_with(&source) {
            continue;
        }
        found = true;
        if !rest.ends_with(&format!("#{rev}\"")) {
            problems.push(format!("Cargo.lock takes Rune from {rest}"));
        }
    }
    if !found {
        problems.push("Cargo.lock has no Rune".to_owned());
    }
    problems
}

/// The build tool in `.crates.toml` of `cargo install` comes from another commit.
pub fn tool(installed: &str, rev: &str) -> Vec<String> {
    let expected = format!("(git+{RUNE}?rev={rev}#{rev})");
    let tool = installed
        .lines()
        .find(|line| line.trim_start().starts_with("\"rune-cli "));
    match tool {
        Some(line) if line.contains(&expected) => Vec::new(),
        Some(line) => vec![format!("the build tool is {}", line.trim())],
        None => vec!["the build tool of Rune is not installed".to_owned()],
    }
}

/// The Kotlin host is not in the Cargo checkout of the pinned commit.
pub fn kotlin(folder: &str, rev: &str) -> Vec<String> {
    let short = rev.get(..7).unwrap_or(rev);
    let expected = format!("/{short}/crates/rune/android/src/main/java/dev/rune");
    if folder.replace('\\', "/").ends_with(&expected) {
        Vec::new()
    } else {
        vec![format!(
            "the Kotlin host comes from {folder}, not from commit {short}"
        )]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REV: &str = "fe9b5cfd5409a32d66958d3ecad4645197ae2c75";
    const OTHER: &str = "0123456789abcdef0123456789abcdef01234567";

    #[test]
    fn the_pin_is_read_from_the_root_manifest() {
        let manifest =
            format!("[workspace.dependencies.rune]\ngit = \"{RUNE}\"\nrev = \"{REV}\"\n");
        assert_eq!(pinned(&manifest), Ok(REV.to_owned()));
        assert!(pinned("[workspace.dependencies.rune]\nrev = \"fe9b5cf\"\n").is_err());
    }

    #[test]
    fn a_lockfile_with_another_rune_fails() {
        let good = format!("source = \"git+{RUNE}?rev={REV}#{REV}\"\n");
        assert_eq!(lock(&good, REV), Vec::<String>::new());
        let bad = format!("{good}source = \"git+{RUNE}?rev={OTHER}#{OTHER}\"\n");
        assert_eq!(lock(&bad, REV).len(), 1);
        assert_eq!(lock("source = \"registry+x\"", REV).len(), 1);
    }

    #[test]
    fn a_build_tool_from_another_commit_fails() {
        let installed = |rev: &str| {
            format!("[v1]\n\"rune-cli 0.0.1 (git+{RUNE}?rev={rev}#{rev})\" = [\"rune\"]\n")
        };
        assert_eq!(tool(&installed(REV), REV), Vec::<String>::new());
        assert_eq!(tool(&installed(OTHER), REV).len(), 1);
        assert_eq!(tool("[v1]\n", REV).len(), 1);
    }

    #[test]
    fn a_kotlin_host_from_another_commit_fails() {
        let folder = |short: &str| {
            format!("/c/git/checkouts/rune-1/{short}/crates/rune/android/src/main/java/dev/rune")
        };
        assert_eq!(kotlin(&folder("fe9b5cf"), REV), Vec::<String>::new());
        assert_eq!(kotlin(&folder("0123456"), REV).len(), 1);
    }
}
