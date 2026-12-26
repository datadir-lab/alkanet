// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Where chats are saved.

use std::ffi::OsString;
use std::path::PathBuf;

/// The folder for the data of this app, as each system expects it.
#[must_use]
pub fn usual() -> Option<PathBuf> {
    choose(std::env::consts::OS, |name| std::env::var_os(name))
}

fn choose(system: &str, variable: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    // The rules for Linux say that a path which is not absolute must be ignored.
    let folder = |name| {
        variable(name)
            .map(PathBuf::from)
            .filter(|path| path.has_root())
    };
    match system {
        "windows" => Some(folder("LOCALAPPDATA")?.join("Alkanet")),
        "macos" => Some(folder("HOME")?.join("Library/Application Support/Alkanet")),
        _ => folder("XDG_DATA_HOME")
            .or_else(|| Some(folder("HOME")?.join(".local/share")))
            .map(|data| data.join("alkanet")),
    }
}

#[cfg(test)]
mod tests {
    use super::choose;
    use std::path::Path;

    #[test]
    fn every_system_has_its_place() {
        let home = |name: &str| (name == "HOME").then(|| "/home/ana".into());
        let linux = choose("linux", home);
        assert_eq!(
            linux.as_deref(),
            Some(Path::new("/home/ana/.local/share/alkanet"))
        );
        let mac = choose("macos", home);
        let expected = "/home/ana/Library/Application Support/Alkanet";
        assert_eq!(mac.as_deref(), Some(Path::new(expected)));
        assert_eq!(choose("windows", home), None);
        let data = |name: &str| match name {
            "XDG_DATA_HOME" => Some("/data".into()),
            _ => home(name),
        };
        assert_eq!(
            choose("linux", data).as_deref(),
            Some(Path::new("/data/alkanet"))
        );
        let relative = |name: &str| match name {
            "XDG_DATA_HOME" => Some("data".into()),
            _ => home(name),
        };
        assert_eq!(choose("linux", relative), linux);
    }
}
