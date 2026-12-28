// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Keeps chats on the disk. Nothing is written that a vault has not sealed. See ADR-0021.

mod accounts;
mod files;
mod row;

#[cfg(test)]
mod tests;

pub use accounts::{Account, share, split};
pub use files::{exists, holds_exactly, read_chosen};

use crate::files::{KeyFile, KeyFolder};
use alkanet_crypto_core::{CryptoError, Drawer, Identity, Random, Vault};
use alkanet_messaging_core::{Changes, NotSaved, Place, Records, Store};
use redb::{
    Database, DatabaseError, ReadableDatabase, ReadableTable, StorageError, TableDefinition,
    TableError,
};
use std::collections::BTreeMap;
use std::fmt::Display;
use std::io::ErrorKind;
use std::path::Path;

const ROWS: TableDefinition<'_, u64, &[u8]> = TableDefinition::new("rows");

/// Why saved chats cannot be opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpenError {
    /// Another program has them open.
    InUse,
    /// The passphrase is wrong or too short, or the key file is damaged.
    Locked(CryptoError),
    /// Something is missing or was changed.
    Damaged,
    /// The system does not let us read or write. Contains its explanation.
    Failed(String),
}

fn failed(error: impl Display) -> OpenError {
    OpenError::Failed(format!("{error}"))
}

fn not_saved(error: impl Display) -> NotSaved {
    NotSaved(format!("{error}"))
}

/// An open folder with saved chats.
pub struct Disk<V> {
    database: Database,
    key_file: Box<dyn KeyFile>,
    vault: V,
    /// Whether the vault has changes that are not in the key file.
    new_keys: bool,
    random: Box<dyn Random + Send>,
    rows: BTreeMap<Place, u64>,
    drawers: BTreeMap<Identity, Drawer>,
    /// Rows without a key, which nobody can read.
    dead: Vec<u64>,
    next_row: u64,
}

impl<V: Vault> Disk<V> {
    /// Opens a folder, or creates it, and returns what is saved there.
    ///
    /// `unlock` gets the contents of the key file, or `None` if there is no key file yet.
    ///
    /// # Errors
    /// See [`OpenError`]. Nothing is deleted or replaced then.
    pub fn open(
        folder: &Path,
        random: Box<dyn Random + Send>,
        unlock: impl FnOnce(Option<&[u8]>) -> Result<V, CryptoError>,
    ) -> Result<(Self, Records), OpenError> {
        files::create_folder(folder).map_err(failed)?;
        let path = files::database(folder);
        let key_file = Box::new(KeyFolder::new(folder));
        let database = create(
            &*key_file,
            || Database::create(&path),
            || files::clear(&path),
        )?;
        Self::start(database, key_file, random, unlock)
    }

    /// For tests that interrupt writes.
    #[cfg(test)]
    fn open_with(
        backend: &(impl redb::StorageBackend + Clone),
        key_file: Box<dyn KeyFile>,
        random: Box<dyn Random + Send>,
        unlock: impl FnOnce(Option<&[u8]>) -> Result<V, CryptoError>,
    ) -> Result<(Self, Records), OpenError> {
        let open = || Database::builder().create_with_backend(backend.clone());
        let clear = || backend.set_len(0).map_err(std::io::Error::other);
        let database = create(&*key_file, open, clear)?;
        Self::start(database, key_file, random, unlock)
    }

    fn start(
        database: Database,
        key_file: Box<dyn KeyFile>,
        random: Box<dyn Random + Send>,
        unlock: impl FnOnce(Option<&[u8]>) -> Result<V, CryptoError>,
    ) -> Result<(Self, Records), OpenError> {
        let locked = key_file.read().map_err(failed)?;
        let vault = unlock(locked.as_deref()).map_err(OpenError::Locked)?;
        let mut disk = Self {
            database,
            key_file,
            vault,
            new_keys: locked.is_none(),
            random,
            rows: BTreeMap::new(),
            drawers: BTreeMap::new(),
            dead: Vec::new(),
            next_row: 0,
        };
        let records = disk.load()?;
        // Without this, a lost key file or database would look like a fresh start.
        let lost_keys = locked.is_none() && disk.next_row > 0;
        let lost_rows = records.is_empty() && disk.vault.drawers().len() > 1;
        if lost_keys || lost_rows {
            return Err(OpenError::Damaged);
        }
        disk.save(&Changes::default())
            .map_err(|NotSaved(reason)| OpenError::Failed(reason))?;
        Ok((disk, records))
    }

    fn load(&mut self) -> Result<Records, OpenError> {
        let mut records = Records::new();
        let reading = self.database.begin_read().map_err(failed)?;
        let table = match reading.open_table(ROWS) {
            Ok(table) => table,
            Err(TableError::TableDoesNotExist(_)) => return Ok(records),
            Err(error) => return Err(failed(error)),
        };
        let known = self.vault.drawers();
        for row in table.iter().map_err(failed)? {
            let (number, sealed) = row.map_err(failed)?;
            let number = number.value();
            self.next_row = number + 1;
            let drawer = row::drawer(sealed.value()).ok_or(OpenError::Damaged)?;
            if !known.contains(&drawer) {
                // The key was deleted, and then a crash kept the row.
                self.dead.push(number);
                continue;
            }
            let opened = row::open(&self.vault, number, sealed.value());
            let (place, value) = opened.ok_or(OpenError::Damaged)?;
            if let Some(chat) = place.chat {
                self.drawers.insert(chat, drawer);
            }
            self.rows.insert(place.clone(), number);
            records.insert(place, value);
        }
        Ok(records)
    }

    fn forget(&mut self, chat: Identity) {
        if let Some(drawer) = self.drawers.remove(&chat) {
            self.vault.remove(drawer);
            self.new_keys = true;
        }
        let dead = &mut self.dead;
        self.rows.retain(|place, row| {
            let keep = place.chat != Some(chat);
            if !keep {
                dead.push(*row);
            }
            keep
        });
    }

    fn drawer(&mut self, chat: Option<Identity>) -> Drawer {
        let Some(chat) = chat else {
            return Drawer::DEVICE;
        };
        if let Some(drawer) = self.drawers.get(&chat) {
            return *drawer;
        }
        let drawer = self.vault.add(&mut *self.random);
        self.drawers.insert(chat, drawer);
        self.new_keys = true;
        drawer
    }

    /// The row of a place. A new one stays reserved if saving fails.
    fn row(&mut self, place: &Place) -> u64 {
        if let Some(row) = self.rows.get(place) {
            return *row;
        }
        let row = self.next_row;
        self.next_row += 1;
        self.rows.insert(place.clone(), row);
        row
    }

    fn seal(&mut self, changes: &Changes) -> Result<Vec<(u64, Vec<u8>)>, NotSaved> {
        let mut sealed = Vec::new();
        for (place, value) in &changes.records {
            if let Some(value) = value {
                let (drawer, row) = (self.drawer(place.chat), self.row(place));
                let bytes = row::seal(&self.vault, drawer, row, (place, value), &mut *self.random);
                let bytes = bytes.map_err(|_| not_saved("The data could not be encrypted."))?;
                sealed.push((row, bytes));
            } else if let Some(row) = self.rows.remove(place) {
                self.dead.push(row);
            }
        }
        Ok(sealed)
    }

    fn write(&self, sealed: &[(u64, Vec<u8>)]) -> Result<(), redb::Error> {
        let writing = self.database.begin_write()?;
        {
            let mut table = writing.open_table(ROWS)?;
            for row in &self.dead {
                table.remove(row)?;
            }
            for (row, bytes) in sealed {
                table.insert(row, bytes.as_slice())?;
            }
        }
        Ok(writing.commit()?)
    }
}

impl<V: Vault> Store for Disk<V> {
    fn save(&mut self, changes: &Changes) -> Result<(), NotSaved> {
        for chat in &changes.forgotten {
            self.forget(*chat);
        }
        let sealed = self.seal(changes)?;
        // Deleted keys are gone before their rows, and new keys are there before theirs.
        if self.new_keys {
            let locked = self.vault.lock(&mut *self.random);
            let locked = locked.map_err(|_| not_saved("The keys could not be encrypted."))?;
            self.key_file.replace(&locked).map_err(not_saved)?;
            self.new_keys = false;
        }
        if !sealed.is_empty() || !self.dead.is_empty() {
            self.write(&sealed).map_err(not_saved)?;
            self.dead.clear();
        }
        Ok(())
    }
}

/// Opens the database, or creates it.
///
/// If the power failed while it was created, it has no valid start, and there are no keys yet. Then it
/// never held anything, so we begin again.
fn create(
    key_file: &dyn KeyFile,
    open: impl Fn() -> Result<Database, DatabaseError>,
    clear: impl Fn() -> std::io::Result<()>,
) -> Result<Database, OpenError> {
    let first = open();
    let no_database = matches!(
        &first,
        Err(DatabaseError::Storage(StorageError::Io(error))) if error.kind() == ErrorKind::InvalidData
    );
    if no_database && key_file.read().map_err(failed)?.is_none() {
        clear().map_err(failed)?;
        return open().map_err(explain);
    }
    first.map_err(explain)
}

fn explain(error: DatabaseError) -> OpenError {
    match error {
        DatabaseError::DatabaseAlreadyOpen => OpenError::InUse,
        DatabaseError::Storage(StorageError::Corrupted(_)) => OpenError::Damaged,
        DatabaseError::Storage(StorageError::Io(error))
            if error.kind() == ErrorKind::InvalidData =>
        {
            OpenError::Damaged
        }
        error => failed(error),
    }
}
