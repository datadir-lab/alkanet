// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A new passphrase, and a new key for every drawer. See ADR-0059.
//!
//! Rows sealed again in place would leave their old copies in the free pages of the database, where an old key file
//! opens them. So every row goes into a new database, which replaces the old one. Only the key file says how far a
//! change got: while it holds the old keys too, the change is not finished, and the next unlock finishes it.

use crate::{Disk, ROWS, not_saved, row};
use alkanet_crypto_core::{CryptoError, Vault};
use alkanet_messaging_core::{Changes, NotSaved, Store};
use redb::{Database, ReadableDatabase, ReadableTable, TableError};
use std::collections::BTreeSet;
use std::fmt::Display;

/// Rows are written in parts of about this many bytes, so that a large store does not need its size in memory.
const PART: usize = 1 << 20;

/// Why the passphrase did not change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChangeError {
    /// The current passphrase is wrong, or the new one is too short. Nothing was written.
    Refused(CryptoError),
    /// The old passphrase still opens everything. Contains the explanation of the system, such as a full disk.
    Failed(String),
    /// It is not clear whether the new keys were saved. The chats are closed until the next unlock, and exactly one
    /// of the two passphrases opens them.
    Unfinished(String),
}

fn unfinished(error: impl Display) -> ChangeError {
    ChangeError::Unfinished(format!("{error}"))
}

impl<V: Vault> Disk<V> {
    /// Changes the passphrase. `renew` gets the current key file, unlocks it with the current passphrase, and returns
    /// a vault for the new one, which still keeps the old keys. `progress` hears the rows done, of all rows.
    ///
    /// # Errors
    /// See [`ChangeError`].
    pub fn change(
        &mut self,
        renew: impl FnOnce(&[u8]) -> Result<V, CryptoError>,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<(), ChangeError> {
        // What is waiting goes into the key file and the old database first, so that the new keys cover every drawer
        // and the copy is complete. Without anything waiting, this writes nothing.
        self.save(&Changes::default())
            .map_err(|NotSaved(reason)| ChangeError::Failed(reason))?;
        let refused = ChangeError::Refused(CryptoError::Invalid);
        let locked = self.folder.read().map_err(failed_change)?.ok_or(refused)?;
        let new = renew(&locked).map_err(ChangeError::Refused)?;
        if !new.is_changing() || self.vault.is_changing() {
            return Err(ChangeError::Refused(CryptoError::Invalid));
        }
        self.folder.remove_next().map_err(failed_change)?;
        if let Err(error) = self.copy(&new, progress) {
            // The space goes back. The old passphrase opens everything as before.
            self.folder.remove_next().map_err(failed_change)?;
            return Err(error);
        }
        self.switch(new)
    }

    /// Writes every row into the next database, sealed with the new keys, under the same number.
    fn copy(&mut self, new: &V, progress: &mut dyn FnMut(u64, u64)) -> Result<(), ChangeError> {
        let live: BTreeSet<u64> = self.rows.values().copied().collect();
        let total = live.len() as u64;
        let next = self.folder.database(true).map_err(failed_change)?;
        let closed = || ChangeError::Failed(String::from("The chats are closed."));
        let database = self.database.as_ref().ok_or_else(closed)?;
        let reading = database.begin_read().map_err(failed_change)?;
        let table = match reading.open_table(ROWS) {
            Ok(table) => Some(table),
            Err(TableError::TableDoesNotExist(_)) => None,
            Err(error) => return Err(failed_change(error)),
        };
        let (mut part, mut size, mut done) = (Vec::new(), 0, 0);
        progress(done, total);
        let rows = table.as_ref().map(ReadableTable::iter).transpose();
        for found in rows.map_err(failed_change)?.into_iter().flatten() {
            let (number, sealed) = found.map_err(failed_change)?;
            let (number, sealed) = (number.value(), sealed.value());
            if !live.contains(&number) {
                continue;
            }
            let damaged = || ChangeError::Failed(String::from("A saved row is damaged."));
            let drawer = row::drawer(sealed).ok_or_else(damaged)?;
            let (place, value) = row::open(new, number, sealed).ok_or_else(damaged)?;
            let resealed = row::seal(new, drawer, number, (&place, &value), &mut *self.random);
            let resealed = resealed.map_err(|_| damaged())?;
            size += resealed.len();
            part.push((number, resealed));
            done += 1;
            if size >= PART {
                self.write_part(&next, &mut part, &mut size)?;
                progress(done, total);
            }
        }
        self.write_part(&next, &mut part, &mut size)?;
        progress(done, total);
        Ok(())
    }

    fn write_part(
        &self,
        next: &Database,
        part: &mut Vec<(u64, Vec<u8>)>,
        size: &mut usize,
    ) -> Result<(), ChangeError> {
        self.write_to(next, part).map_err(failed_change)?;
        part.clear();
        *size = 0;
        Ok(())
    }

    /// Saves the new keys, puts the next database in place, and then forgets the old keys.
    fn switch(&mut self, new: V) -> Result<(), ChangeError> {
        let locked = new.lock(&mut *self.random);
        let locked = locked.map_err(|_| ChangeError::Failed(String::from("No keys.")))?;
        if let Err(error) = self.folder.replace(&locked) {
            // The replacement may have happened. Nothing may be saved under either key until the next unlock.
            self.database = None;
            return Err(unfinished(error));
        }
        self.vault = new;
        // Windows cannot replace a file that is open.
        self.database = None;
        self.folder.promote().map_err(unfinished)?;
        self.database = Some(self.folder.database(false).map_err(unfinished)?);
        // Rows that waited to be deleted were not copied.
        self.dead.clear();
        self.vault.finish_change();
        self.new_keys = true;
        // If this fails, the next save or unlock tries again. The old keys open nothing that is still there.
        let _ = self.save(&Changes::default());
        Ok(())
    }
}

fn failed_change(error: impl Display) -> ChangeError {
    let NotSaved(reason) = not_saved(error);
    ChangeError::Failed(reason)
}
