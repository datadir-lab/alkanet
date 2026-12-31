// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Strings for the system: wide, ending with a zero, and command lines quoted by the Windows rules.

use std::ffi::{OsStr, OsString};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

const QUOTE: u16 = b'"' as u16;
const BACKSLASH: u16 = b'\\' as u16;
const SPACE: u16 = b' ' as u16;

/// A string ending with a zero. A zero inside would cut it short, so it is refused.
pub fn wide(text: &OsStr) -> io::Result<Vec<u16>> {
    let mut wide: Vec<u16> = text.encode_wide().collect();
    ended(&mut wide)?;
    Ok(wide)
}

fn ended(wide: &mut Vec<u16>) -> io::Result<()> {
    if wide.contains(&0) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "a zero inside"));
    }
    wide.push(0);
    Ok(())
}

/// The full path of the program, with `.` and `..` resolved, so that no search can pick another program.
pub fn absolute(program: &Path) -> io::Result<PathBuf> {
    std::path::absolute(program)
}

/// The only settings that the program gets: where the system and the person's folders are. Windows needs them to set up
/// the `AppContainer` (without them `CreateProcessW` fails with `ERROR_ENVVAR_NOT_FOUND`), and points the folders of
/// the person to folders of the `AppContainer`. Nothing else, such as `PATH`, reaches the program.
const SETTINGS: [&str; 6] = [
    "APPDATA",
    "LOCALAPPDATA",
    "SystemRoot",
    "TEMP",
    "TMP",
    "USERPROFILE",
];

/// An environment block with only the `SETTINGS` that this program has, sorted, ending with two zeros.
pub fn environment() -> io::Result<Vec<u16>> {
    let mut block = Vec::new();
    for name in SETTINGS {
        if let Some(value) = std::env::var_os(name) {
            let mut setting = OsString::from(name);
            setting.push("=");
            setting.push(value);
            block.extend(wide(&setting)?);
        }
    }
    if block.is_empty() {
        block.push(0);
    }
    block.push(0);
    Ok(block)
}

/// The folder that the program starts in: the system folder, which every `AppContainer` may read. The folder of the
/// app may be closed to it. `None` if the system does not say where it is.
pub fn system_folder() -> io::Result<Option<Vec<u16>>> {
    let Some(root) = std::env::var_os("SystemRoot") else {
        return Ok(None);
    };
    let folder = Path::new(&root).join("System32");
    Ok(Some(wide(folder.as_os_str())?))
}

/// The program and its arguments, as `CreateProcessW` and the program read them, ending with a zero.
pub fn command_line(program: &Path, arguments: &[OsString]) -> io::Result<Vec<u16>> {
    let mut line = Vec::new();
    quote(program.as_os_str(), &mut line);
    for argument in arguments {
        line.push(SPACE);
        quote(argument, &mut line);
    }
    ended(&mut line)?;
    Ok(line)
}

/// Backslashes count only before a quote: `2n` of them and a quote stand for `n` backslashes and the quote.
fn quote(argument: &OsStr, line: &mut Vec<u16>) {
    let units: Vec<u16> = argument.encode_wide().collect();
    let special = [SPACE, u16::from(b'\t'), u16::from(b'\n'), 0x0b, QUOTE];
    if !units.is_empty() && !units.iter().any(|unit| special.contains(unit)) {
        line.extend(units);
        return;
    }
    line.push(QUOTE);
    let mut backslashes = 0;
    for unit in units {
        if unit == QUOTE {
            line.extend(std::iter::repeat_n(BACKSLASH, backslashes + 1));
        }
        backslashes = if unit == BACKSLASH {
            backslashes + 1
        } else {
            0
        };
        line.push(unit);
    }
    line.extend(std::iter::repeat_n(BACKSLASH, backslashes));
    line.push(QUOTE);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(arguments: &[&str]) -> String {
        let arguments: Vec<OsString> = arguments.iter().map(Into::into).collect();
        let mut line = command_line(Path::new(r"C:\a b\x.exe"), &arguments).expect("no zero");
        line.pop();
        String::from_utf16(&line).expect("it was text")
    }

    #[test]
    fn arguments_are_quoted_by_the_windows_rules() {
        assert_eq!(line(&[]), r#""C:\a b\x.exe""#);
        assert_eq!(line(&["show", ""]), r#""C:\a b\x.exe" show """#);
        assert_eq!(line(&["a b", r"c\d"]), r#""C:\a b\x.exe" "a b" c\d"#);
        assert_eq!(line(&[r#"say "hi""#]), r#""C:\a b\x.exe" "say \"hi\"""#);
        assert_eq!(line(&[r"end\ ", r"x\"]), r#""C:\a b\x.exe" "end\ " x\"#);
        assert_eq!(line(&[r"a b\"]), r#""C:\a b\x.exe" "a b\\""#);
        assert_eq!(line(&[r#"a\"b"#]), r#""C:\a b\x.exe" "a\\\"b""#);
    }

    #[test]
    fn the_environment_holds_only_folders() {
        let block = environment().expect("no zero");
        assert!(block.ends_with(&[0, 0]));
        let text = String::from_utf16_lossy(&block);
        for setting in text.split('\0').filter(|setting| !setting.is_empty()) {
            let name = setting.split('=').next().unwrap_or_default();
            assert!(SETTINGS.contains(&name), "{name} reaches the program");
        }
    }

    #[test]
    fn a_zero_inside_is_refused() {
        assert!(wide(OsStr::new("a\0b")).is_err());
        assert_eq!(wide(OsStr::new("ab")).expect("no zero"), [97, 98, 0]);
    }
}
