// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Opening the database file.

use crate::files::KeyFile;
use crate::{OpenError, failed};
use redb::{Database, DatabaseError, StorageError};
use std::io::ErrorKind;

/// Opens the database, or creates it.
///
/// If the power failed while it was created, it has no valid start, and there are no keys yet. Then it
/// never held anything, so we begin again.
pub fn create(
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
