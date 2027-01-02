// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! How our own list of devices changes: the main device adds, removes and renews, the others learn.

use crate::account::{Account, Refused};
use crate::device::Device;
use crate::own::{Own, Role};
use crate::statement::Proof;
use crate::statement::{DeviceList, Issue, MAX_DEVICES};
use alkanet_crypto_core::{AccountKey, Identity, Moment, Verifier};
use alloc::vec::Vec;

/// How old our newest list may get, in milliseconds, before the main device signs it again. Contacts stop
/// trusting a list after [`crate::LIST_COUNTS_FOR`], so a weekly one keeps them sure that nobody hides a newer one.
pub const RENEW_AFTER: u64 = 7 * 24 * 3_600_000;

/// Why the main device did not add a device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAdded {
    /// Only the main device signs lists.
    NotMain,
    /// The list has [`MAX_DEVICES`] already.
    Full,
    /// The device, or its key, is listed already.
    Twice,
    /// The device did not sign that it joins this account.
    NotSigned,
}

/// Why the main device did not remove a device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotRemoved {
    /// Only the main device signs lists.
    NotMain,
    /// The main device cannot remove itself: the list would have no main device.
    Main,
    /// The device is not listed.
    NotListed,
}

/// What a valid, newer own list meant for this device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Learned {
    /// This device is still listed, and holds the new list now.
    Kept,
    /// The main device removed this device. It keeps the list it had, and must stop writing.
    Removed,
}

impl<K: AccountKey> Own<K> {
    /// Adds a device that signed [`Device::join`] for this account, with the next list number.
    ///
    /// # Errors
    /// See [`NotAdded`]. The list stays the same.
    pub fn add(
        &mut self,
        device: Device,
        moment: Moment<'_>,
        verifier: &impl Verifier,
    ) -> Result<(), NotAdded> {
        if !self.is_main() {
            return Err(NotAdded::NotMain);
        }
        let list = &self.proof.list;
        if list.devices.len() >= MAX_DEVICES {
            return Err(NotAdded::Full);
        }
        let same = |listed: &Device| listed.identity == device.identity || listed.key == device.key;
        if list.devices.iter().any(same) {
            return Err(NotAdded::Twice);
        }
        if !device.agreed(self.id(), verifier) {
            return Err(NotAdded::NotSigned);
        }
        let mut devices = list.devices.clone();
        devices.push(device);
        self.sign_next(devices, moment).ok_or(NotAdded::Full)
    }

    /// Removes a device from the list, with the next list number. Contacts and our other devices who get
    /// the new list forget the device.
    ///
    /// # Errors
    /// See [`NotRemoved`]. The list stays the same.
    pub fn remove(&mut self, device: Identity, moment: Moment<'_>) -> Result<(), NotRemoved> {
        let Some(main) = self.main() else {
            return Err(NotRemoved::NotMain);
        };
        let main = main.public();
        let list = &self.proof.list;
        let listed = list.devices.iter().find(|listed| listed.identity == device);
        let Some(listed) = listed else {
            return Err(NotRemoved::NotListed);
        };
        if listed.key == main {
            return Err(NotRemoved::Main);
        }
        let mut devices = list.devices.clone();
        devices.retain(|listed| listed.identity != device);
        self.sign_next(devices, moment).ok_or(NotRemoved::NotListed)
    }

    /// Takes a newer list that the main device signed, on another own device.
    ///
    /// # Errors
    /// If it is not valid or not newer. What we know stays the same. A valid newer list without `device`
    /// is [`Learned::Removed`], not an error, and also leaves what we know the same.
    pub fn learn(
        &mut self,
        proof: Proof,
        device: Identity,
        now: u64,
        verifier: &impl Verifier,
    ) -> Result<Learned, Refused> {
        let id = self.id().clone();
        let mut account = Account::meet(id, self.proof.clone(), now, verifier)?;
        account.learn(proof, now, verifier)?;
        if !account.proof().list.has(device) {
            return Ok(Learned::Removed);
        }
        self.proof = account.proof().clone();
        Ok(Learned::Kept)
    }

    /// Signs the list again with the same devices and the next number, if it is [`RENEW_AFTER`] old. Returns
    /// whether it did, so that contacts can be shown the new one. Only the main device holds the key for it.
    pub fn renew(&mut self, moment: Moment<'_>) -> bool {
        let issue = self.proof.list.issue;
        if !self.is_main() || moment.now < issue.at.saturating_add(RENEW_AFTER) {
            return false;
        }
        let devices = self.proof.list.devices.clone();
        self.sign_next(devices, moment).is_some()
    }

    /// Signs `devices` as the next list. `None` on another device, or if the numbers ran out.
    fn sign_next(&mut self, devices: Vec<Device>, moment: Moment<'_>) -> Option<()> {
        let Role::Main { main, .. } = &self.role else {
            return None;
        };
        let Moment { now, random } = moment;
        let issue = self.proof.list.issue;
        let issue = Issue {
            number: issue.number.checked_add(1)?,
            at: now,
            ..issue
        };
        let id = self.id().clone();
        self.proof.list = DeviceList::sign(&id, issue, devices, main, random);
        Some(())
    }
}
