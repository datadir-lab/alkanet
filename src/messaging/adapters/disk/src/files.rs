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
