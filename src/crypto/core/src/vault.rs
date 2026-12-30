// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Protects what is saved on the device.

use crate::{CryptoError, Random};
use alloc::vec::Vec;

/// Things that are deleted together, and share a key that nothing else uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Drawer(pub [u8; 16]);

impl Drawer {
    /// For what belongs to no chat. It always exists.
    pub const DEVICE: Self = Self([0; 16]);
}

/// Keys for saved data. It does no I/O: whoever uses it saves the bytes.
pub trait Vault {
    /// All drawers, starting with [`Drawer::DEVICE`].
    fn drawers(&self) -> Vec<Drawer>;

    /// Creates a drawer with a new key. Save [`Vault::lock`] before anything that is in the drawer.
    fn add(&mut self, random: &mut dyn Random) -> Drawer;

    /// Deletes the key of a drawer. Once [`Vault::lock`] is saved, nobody can read the drawer.
    fn remove(&mut self, drawer: Drawer);

    /// All keys, encrypted. Each call gives different bytes.
    ///
    /// # Errors
    /// If they cannot be encrypted.
    fn lock(&self, random: &mut dyn Random) -> Result<Vec<u8>, CryptoError>;

    /// Encrypts `content`. `place` says where it is kept, and is needed again to open it.
    ///
    /// # Errors
    /// If there is no such drawer.
    fn seal(
        &self,
        drawer: Drawer,
        place: &[u8],
        content: &[u8],
        random: &mut dyn Random,
    ) -> Result<Vec<u8>, CryptoError>;

    /// # Errors
    /// If there is no such drawer, or the content was damaged, changed or moved.
    fn open(&self, drawer: Drawer, place: &[u8], sealed: &[u8]) -> Result<Vec<u8>, CryptoError>;

    /// Whether it still keeps the old keys of a passphrase change that is not finished. [`Vault::open`] uses them
    /// too, [`Vault::seal`] never. See ADR-0055.
    fn is_changing(&self) -> bool {
        false
    }

    /// Deletes the old keys of a passphrase change. Once [`Vault::lock`] is saved, nobody can read what they sealed.
    fn finish_change(&mut self) {}
}
