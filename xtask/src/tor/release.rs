// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Checks the pinned Tor programs against the list that the Tor Project signed, and looks for a newer version.
//! See ADR-0029.

use super::{PINNED, SOURCE, download, run, version};
use std::fs;
use std::path::Path;

const KEY: &str = include_str!("../../../plugins/tor/key.asc");
/// Tor Browser Developers. The Tor Project names it on <https://support.torproject.org>.
const FINGERPRINT: &str = "EF6E286DDA85EA2A4BA7DE684E2C6E8793298290";
const LIST: &str = "sha256sums-signed-build.txt";
const NEWEST: &str =
    "https://aus1.torproject.org/torbrowser/update_3/release/download-linux-x86_64.json";
const FOLDER: &str = "target/tor/release";

/// Only the daily run fails because of a newer version. Otherwise it would stop unrelated work.
pub fn check() -> Result<(), String> {
    let folder = Path::new(FOLDER);
    let _ = fs::remove_dir_all(folder);
    fs::create_dir_all(folder).map_err(|error| format!("{FOLDER}: {error}"))?;
    let first = PINNED.lines().next().unwrap_or_default();
    let ours = version(first);
    let signature = format!("{LIST}.asc");
    for file in [LIST, &signature] {
        download(folder, &format!("{SOURCE}/{ours}/{file}"), file)?;
    }
    fs::write(folder.join("key.asc"), KEY).map_err(|error| error.to_string())?;
    // A key ring of its own, so that no other key counts.
    let gpg = [
        "--batch",
        "--no-autostart",
        "--homedir",
        ".",
        "--status-fd",
        "1",
    ];
    run(
        folder,
        "gpg",
        &[&gpg[..], &["--import", "key.asc"]].concat(),
    )?;
    let said = run(
        folder,
        "gpg",
        &[&gpg[..], &["--verify", &signature, LIST]].concat(),
    )?;
    if !is_signed(&said) {
        return Err(format!("{LIST} is not signed by {FINGERPRINT}: {said}"));
    }
    let list = fs::read_to_string(folder.join(LIST)).map_err(|error| error.to_string())?;
    if let Some(line) = missing(PINNED, &list) {
        return Err(format!("the Tor Project did not sign this: {line}"));
    }
    println!("Tor {ours} is what the Tor Project signed");
    download(folder, NEWEST, "newest.json")?;
    let newest = fs::read_to_string(folder.join("newest.json"));
    let newest = newest.map_err(|error| error.to_string())?;
    let newest = version_in(&newest).ok_or("the Tor Project names no version")?;
    if newest == ours {
        return Ok(());
    }
    let news = format!("Tor {newest} is out, and we have {ours}. See plugins/tor/README.md");
    if std::env::var("GITHUB_EVENT_NAME").is_ok_and(|event| event == "schedule") {
        return Err(news);
    }
    println!("{news}");
    Ok(())
}

/// Whether gpg says that a signature is valid, and that it belongs to the right key. The last word names the main
/// key, also if one of its subkeys signed.
fn is_signed(said: &str) -> bool {
    let valid = |line: &str| {
        line.starts_with("[GNUPG:] VALIDSIG ")
            && line.split_whitespace().last() == Some(FINGERPRINT)
    };
    said.lines().any(valid)
}

fn missing<'a>(ours: &'a str, signed: &str) -> Option<&'a str> {
    ours.lines()
        .find(|line| !signed.lines().any(|other| other == *line))
}

fn version_in(json: &str) -> Option<&str> {
    let (_, rest) = json.split_once("\"version\"")?;
    rest.split('"').nth(1)
}

#[cfg(test)]
mod tests {
    use super::{FINGERPRINT, is_signed, missing, version_in};

    #[test]
    fn only_the_right_key_counts() {
        let by = |key: &str| format!("[GNUPG:] VALIDSIG 022D 2026-12-01 1 0 4 0 1 10 00 {key}\r\n");
        assert!(is_signed(&by(FINGERPRINT)));
        assert!(!is_signed(&by("0123456789ABCDEF0123456789ABCDEF01234567")));
        assert!(!is_signed(&format!("[GNUPG:] BADSIG {FINGERPRINT}")));
        assert!(!is_signed(""));
    }

    #[test]
    fn every_line_has_to_be_signed() {
        assert_eq!(missing("a  x\nb  y", "b  y\nc  z\na  x"), None);
        assert_eq!(missing("a  x\nb  y", "a  x\nb  z"), Some("b  y"));
    }

    #[test]
    fn reads_the_newest_version() {
        assert_eq!(
            version_in(r#"{ "binary": "x", "version" : "16.0.4" }"#),
            Some("16.0.4")
        );
        assert_eq!(version_in("{}"), None);
    }
}
