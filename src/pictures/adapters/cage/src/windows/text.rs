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

/// The full path of the program, without the `\\?\` that `canonicalize` adds to a short path with a drive.
pub fn absolute(program: &Path) -> io::Result<PathBuf> {
    let full = std::fs::canonicalize(program)?;
    let short = full.to_str().and_then(|text| text.strip_prefix(r"\\?\"));
    let drive = short.filter(|rest| rest.get(1..3) == Some(r":\") && rest.len() < 260);
    Ok(drive.map_or(full.clone(), PathBuf::from))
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
    fn a_zero_inside_is_refused() {
        assert!(wide(OsStr::new("a\0b")).is_err());
        assert_eq!(wide(OsStr::new("ab")).expect("no zero"), [97, 98, 0]);
    }
}
