// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Opening the database file.

use crate::files::Folder;
use crate::{OpenError, failed};
use redb::{Database, DatabaseError, StorageError};
use std::io::ErrorKind;

/// Opens the database, or creates it.
///
/// If the power failed while it was created, it has no valid start, and there are no keys yet. Then it
/// never held anything, so we begin again.
pub fn create(folder: &dyn Folder) -> Result<Database, OpenError> {
    let first = folder.database(false);
    let no_database = matches!(
        &first,
        Err(DatabaseError::Storage(StorageError::Io(error))) if error.kind() == ErrorKind::InvalidData
    );
    if no_database && folder.read().map_err(failed)?.is_none() {
        folder.clear().map_err(failed)?;
        return folder.database(false).map_err(explain);
    }
    first.map_err(explain)
}

pub fn explain(error: DatabaseError) -> OpenError {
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
