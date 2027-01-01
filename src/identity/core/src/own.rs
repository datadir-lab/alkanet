// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Our own account, on its main device.

use crate::card::{Card, Shown};
use crate::device::Device;
use crate::meeting::Introduction;
use crate::statement::{DeviceList, Issue, Named, Proof, Term};
use alkanet_crypto_core::{
    AccountKey, CryptoError, Identity, IdentitySigner, Moment, PublicKey, Random,
};
use alkanet_envelope_core::Known;

/// How old our newest list may get, in milliseconds, before the main device signs it again. Contacts stop
/// trusting a list after [`crate::LIST_COUNTS_FOR`], so a weekly one keeps them sure that nobody hides a newer one.
pub const RENEW_AFTER: u64 = 7 * 24 * 3_600_000;
use alloc::vec;
use alloc::vec::Vec;

/// The private keys of an account, and the proof that others need.
pub struct Own<K> {
    /// Stays on this device until it can be written down, see the spec about several devices.
    recovery: K,
    main: K,
    proof: Proof,
}

/// An account as bytes. The keys are private, and only a [`alkanet_crypto_core::Vault`] may keep them.
pub struct SavedAccount<T> {
    pub recovery: T,
    pub main: T,
    pub proof: T,
}

impl<K: AccountKey> Own<K> {
    /// Creates an account with this device as its only one.
    pub fn create(device: &impl IdentitySigner, moment: Moment<'_>) -> Self {
        let Moment { now, random } = moment;
        let (recovery, main) = (K::create(random), K::create(random));
        let id = recovery.public();
        let named = Named {
            recovery: id.clone(),
            main: main.public(),
        };
        let term = Term::sign(&id, 1, named, &recovery, random);
        let device = Device::join(&id, device, &main, random);
        let issue = Issue {
            term: 1,
            number: 1,
            at: now,
        };
        let list = DeviceList::sign(&id, issue, vec![device], &main, random);
        let terms = vec![term];
        Self {
            recovery,
            main,
            proof: Proof { terms, list },
        }
    }

    /// # Panics
    /// Never, because an account is created with a term, and restored only with one.
    pub fn id(&self) -> &PublicKey {
        self.proof.account().expect("there is a first term")
    }

    /// Shows our account to someone, at the start of a chat with `keys` from an invite.
    pub fn introduce(&self, to: &PublicKey, keys: &[u8], random: &mut dyn Random) -> Introduction {
        Introduction::sign(self.proof.clone(), to, keys, &self.main, random)
    }

    /// Signs what strangers see at our public address.
    pub fn card(&self, shown: Shown, random: &mut dyn Random) -> Card {
        Card::sign(self.proof.clone(), shown, &self.main, random)
    }

    /// Our newest list, as events name it.
    pub const fn known(&self) -> Known {
        self.proof.known()
    }

    /// Signs the list again with the same devices and the next number, if it is [`RENEW_AFTER`] old. Returns
    /// whether it did, so that contacts can be shown the new one. Only the main device holds the key for it.
    pub fn renew(&mut self, moment: Moment<'_>) -> bool {
        let Moment { now, random } = moment;
        let issue = self.proof.list.issue;
        if now < issue.at.saturating_add(RENEW_AFTER) {
            return false;
        }
        let Some(number) = issue.number.checked_add(1) else {
            return false;
        };
        let issue = Issue {
            number,
            at: now,
            ..issue
        };
        let devices = self.proof.list.devices.clone();
        let id = self.id().clone();
        self.proof.list = DeviceList::sign(&id, issue, devices, &self.main, random);
        true
    }

    pub fn save(&self) -> SavedAccount<Vec<u8>> {
        SavedAccount {
            recovery: self.recovery.save(),
            main: self.main.save(),
            proof: self.proof.encode(),
        }
    }

    /// Reads what [`Own::save`] wrote, on the device with this identity.
    ///
    /// # Errors
    /// If it is damaged, or the parts do not belong together.
    pub fn restore(saved: &SavedAccount<&[u8]>, device: Identity) -> Result<Self, CryptoError> {
        let proof = Proof::decode(saved.proof).map_err(|_| CryptoError::Invalid)?;
        let (recovery, main) = (K::restore(saved.recovery)?, K::restore(saved.main)?);
        let last = proof.terms.last().ok_or(CryptoError::Invalid)?;
        let ours = last.recovery == recovery.public() && last.main == main.public();
        if !ours || !proof.list.has(device) {
            return Err(CryptoError::Invalid);
        }
        Ok(Self {
            recovery,
            main,
            proof,
        })
    }
}
