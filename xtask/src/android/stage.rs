// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A copy of Rune's Kotlin host without its video player, which downloads over HTTP (ADR-0018).

use std::fs;
use std::path::Path;

/// Files of the host that download playlists and videos.
pub const LEFT_OUT: [&str; 2] = ["RuneHlsEngine.kt", "RuneMediaPlayer.kt"];

/// The only line outside them that uses the player. Rust handles a missing player.
const PLAYER_START: &str = "        RuneMediaPlayer.init(context)\n";

/// `RuneView.kt` without the start of the player. Fails if Rune changed that line.
pub fn without_player(view: &str) -> Result<String, String> {
    match view.matches(PLAYER_START).count() {
        1 => Ok(view.replacen(PLAYER_START, "", 1)),
        count => Err(format!(
            "RuneView.kt starts the video player {count} times instead of once; check the new Rune"
        )),
    }
}

/// A source that still names the player.
pub fn names_player(source: &str) -> bool {
    source.contains("RuneMediaPlayer") || source.contains("RuneHlsEngine")
}

/// Copies the host from `from` to `to`, without the player.
pub fn copy(from: &Path, to: &Path) -> Result<(), String> {
    let _ = fs::remove_dir_all(to);
    fs::create_dir_all(to).map_err(|error| format!("{}: {error}", to.display()))?;
    let entries = fs::read_dir(from).map_err(|error| format!("{}: {error}", from.display()))?;
    for entry in entries {
        let path = entry.map_err(|error| error.to_string())?.path();
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let is_kotlin = path.extension().is_some_and(|extension| extension == "kt");
        if !is_kotlin || LEFT_OUT.contains(&name.as_str()) {
            continue;
        }
        let mut source = fs::read_to_string(&path).map_err(|error| format!("{name}: {error}"))?;
        if name == "RuneView.kt" {
            source = without_player(&source)?;
        }
        if names_player(&source) {
            return Err(format!("{name} still uses the video player of Rune"));
        }
        fs::write(to.join(&name), source).map_err(|error| format!("{name}: {error}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_player_start_is_removed_once() {
        let view = format!("init {{\n        System.loadLibrary(libName)\n{PLAYER_START}    }}\n");
        let copied = without_player(&view).expect("one start");
        assert!(!names_player(&copied));
    }

    #[test]
    fn a_changed_player_start_fails() {
        assert!(
            without_player("init {\n        RuneMediaPlayer.init(context, true)\n}\n").is_err()
        );
        let twice = format!("{PLAYER_START}{PLAYER_START}");
        assert!(without_player(&twice).is_err());
    }
}
