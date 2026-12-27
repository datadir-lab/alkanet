// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The folder with saved chats.

use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

const DATABASE: &str = "chats.redb";
const KEYS: &str = "keys";
const NEW_KEYS: &str = "keys.new";

/// Whether a folder has saved chats, which need their passphrase.
#[must_use]
pub fn exists(folder: &Path) -> bool {
    folder.join(KEYS).exists()
}

/// Whether a folder holds exactly these files, with these hashes. An additional file counts as a difference, because
/// a program can load what lies next to it. See ADR-0029.
#[must_use]
pub fn holds_exactly(
    folder: &Path,
    files: &[(&str, [u8; 32])],
    hash: impl Fn(&[u8]) -> [u8; 32],
) -> bool {
    let Ok(entries) = fs::read_dir(folder) else {
        return false;
    };
    let is_same = |(name, sum): &(&str, [u8; 32])| {
        fs::read(folder.join(name)).is_ok_and(|bytes| hash(&bytes) == *sum)
    };
    !files.is_empty() && entries.count() == files.len() && files.iter().all(is_same)
}

pub fn database(folder: &Path) -> PathBuf {
    folder.join(DATABASE)
}

/// Creates the folder. On Unix, no other user can look inside.
pub fn create_folder(folder: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(folder)
}

/// Empties a file.
pub fn clear(path: &Path) -> io::Result<()> {
    File::create(path)?.sync_all()
}

/// The file with the locked keys.
pub trait KeyFile: Send {
    /// `None` if there is no such file yet.
    fn read(&self) -> io::Result<Option<Vec<u8>>>;

    /// Replaces the file completely or not at all, and returns once that would survive a power failure.
    fn replace(&mut self, keys: &[u8]) -> io::Result<()>;
}

pub struct KeyFolder(PathBuf);

impl KeyFolder {
    pub fn new(folder: &Path) -> Self {
        Self(folder.to_owned())
    }
}

impl KeyFile for KeyFolder {
    fn read(&self) -> io::Result<Option<Vec<u8>>> {
        match fs::read(self.0.join(KEYS)) {
            Ok(keys) => Ok(Some(keys)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn replace(&mut self, keys: &[u8]) -> io::Result<()> {
        let (new, current) = (self.0.join(NEW_KEYS), self.0.join(KEYS));
        let mut file = File::create(&new)?;
        file.write_all(keys)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&new, &current)?;
        // The rename has to reach the disk too. Windows writes it with the file, Unix with the folder.
        OpenOptions::new().write(true).open(&current)?.sync_all()?;
        #[cfg(unix)]
        File::open(&self.0)?.sync_all()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{fs, holds_exactly};

    /// Good enough to tell the files of this test apart.
    fn hash(bytes: &[u8]) -> [u8; 32] {
        let mut hash = [0; 32];
        hash[..bytes.len()].copy_from_slice(bytes);
        hash
    }

    #[test]
    fn a_changed_missing_or_additional_file_is_noticed() {
        let folder = std::env::temp_dir().join(format!("alkanet-exact-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let files = [("program", hash(b"one")), ("library", hash(b"two"))];
        assert!(!holds_exactly(&folder, &files, hash), "no folder");
        fs::create_dir_all(&folder).unwrap();
        let write = |name: &str, text: &str| fs::write(folder.join(name), text).unwrap();
        write("program", "one");
        assert!(!holds_exactly(&folder, &files, hash), "one is missing");
        write("library", "two");
        assert!(holds_exactly(&folder, &files, hash));
        assert!(!holds_exactly(&folder, &[], hash), "nothing is expected");
        write("library", "three");
        assert!(!holds_exactly(&folder, &files, hash), "one is changed");
        write("library", "two");
        write("planted", "");
        assert!(!holds_exactly(&folder, &files, hash), "one more");
        fs::remove_dir_all(&folder).unwrap();
    }
}
