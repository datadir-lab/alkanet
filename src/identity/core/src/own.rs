// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Our own account, on its main device or on one of its other devices.

use crate::account::{Account, Refused};
use crate::card::{Card, Shown};
use crate::device::Device;
use crate::meeting::Introduction;
use crate::statement::{DeviceList, Issue, MAX_DEVICES, Named, Proof, Term};
use alkanet_crypto_core::{
    AccountKey, CryptoError, Identity, IdentitySigner, Moment, PublicKey, Random, Secret, Verifier,
};
use alkanet_envelope_core::Known;

/// How old our newest list may get, in milliseconds, before the main device signs it again. Contacts stop
/// trusting a list after [`crate::LIST_COUNTS_FOR`], so a weekly one keeps them sure that nobody hides a newer one.
pub const RENEW_AFTER: u64 = 7 * 24 * 3_600_000;
use alloc::vec;
use alloc::vec::Vec;

/// The private keys of an account, if this is its main device, and the proof that others need.
pub struct Own<K> {
    role: Role<K>,
    proof: Proof,
}

/// Only the main device holds the keys that sign. Another device of the account can never sign a list.
enum Role<K> {
    Main {
        /// Stays on this device until it can be written down, see the spec about several devices.
        recovery: K,
        main: K,
    },
    Member,
}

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

/// An account as bytes. The keys are private, and only a [`alkanet_crypto_core::Vault`] may keep them.
pub struct SavedAccount<K, P = K> {
    pub recovery: K,
    pub main: K,
    pub proof: P,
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
            role: Role::Main { recovery, main },
            proof: Proof { terms, list },
        }
    }

    /// Holds the account on a device that is not the main one. It has no key, and cannot change the list.
    ///
    /// # Errors
    /// If the list does not name this device, or names it as the main one.
    pub fn member(proof: Proof, device: Identity) -> Result<Self, CryptoError> {
        let main = proof.terms.last().map(|term| &term.main);
        let mut devices = proof.list.devices.iter();
        let listed = devices.find(|listed| listed.identity == device);
        match listed {
            Some(listed) if Some(&listed.key) != main => Ok(Self {
                role: Role::Member,
                proof,
            }),
            _ => Err(CryptoError::Invalid),
        }
    }

    /// Whether this device holds the keys of the account.
    pub const fn is_main(&self) -> bool {
        matches!(self.role, Role::Main { .. })
    }

    /// What others need to check who belongs to the account, and what another own device starts with.
    pub const fn proof(&self) -> &Proof {
        &self.proof
    }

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
        let Role::Main { main, .. } = &self.role else {
            return Err(NotAdded::NotMain);
        };
        let Moment { now, random } = moment;
        let list = &self.proof.list;
        if list.devices.len() >= MAX_DEVICES {
            return Err(NotAdded::Full);
        }
        let same = |listed: &Device| listed.identity == device.identity || listed.key == device.key;
        if list.devices.iter().any(same) {
            return Err(NotAdded::Twice);
        }
        let id = self.id().clone();
        if !device.agreed(&id, verifier) {
            return Err(NotAdded::NotSigned);
        }
        let number = list.issue.number.checked_add(1).ok_or(NotAdded::Full)?;
        let issue = Issue {
            number,
            at: now,
            ..list.issue
        };
        let mut devices = list.devices.clone();
        devices.push(device);
        self.proof.list = DeviceList::sign(&id, issue, devices, main, random);
        Ok(())
    }

    /// Takes a newer list that the main device signed, on another own device.
    ///
    /// # Errors
    /// If it is not valid, not newer, or no longer names `device`. What we know stays the same.
    pub fn learn(
        &mut self,
        proof: Proof,
        device: Identity,
        now: u64,
        verifier: &impl Verifier,
    ) -> Result<(), Refused> {
        let id = self.id().clone();
        let mut account = Account::meet(id, self.proof.clone(), now, verifier)?;
        account.learn(proof, now, verifier)?;
        if !account.proof().list.has(device) {
            return Err(Refused::Invalid);
        }
        self.proof = account.proof().clone();
        Ok(())
    }

    /// # Panics
    /// Never, because an account is created with a term, and restored only with one.
    pub fn id(&self) -> &PublicKey {
        self.proof.account().expect("there is a first term")
    }

    /// Shows our account to someone, at the start of a chat with `keys` from an invite.
    /// Only the main device can, so `None` on another device.
    pub fn introduce(
        &self,
        to: &PublicKey,
        keys: &[u8],
        random: &mut dyn Random,
    ) -> Option<Introduction> {
        let main = self.main()?;
        Some(Introduction::sign(
            self.proof.clone(),
            to,
            keys,
            main,
            random,
        ))
    }

    /// Shows our account to a contact who knows our terms up to term `known`: only the terms after it, and our list.
    /// See [`Proof::since`]. Only the main device can, so `None` on another device.
    pub fn introduce_since(&self, known: u64, random: &mut dyn Random) -> Option<Introduction> {
        let mut introduction = self.introduce(&PublicKey(Vec::new()), &[], random)?;
        introduction.proof = self.proof.since(known);
        Some(introduction)
    }

    /// Signs what strangers see at our public address. Only the main device can, so `None` on another device.
    pub fn card(&self, shown: Shown, random: &mut dyn Random) -> Option<Card> {
        let main = self.main()?;
        Some(Card::sign(self.proof.clone(), shown, main, random))
    }

    const fn main(&self) -> Option<&K> {
        match &self.role {
            Role::Main { main, .. } => Some(main),
            Role::Member => None,
        }
    }

    /// Our newest list, as events name it.
    pub const fn known(&self) -> Known {
        self.proof.known()
    }

    /// Signs the list again with the same devices and the next number, if it is [`RENEW_AFTER`] old. Returns
    /// whether it did, so that contacts can be shown the new one. Only the main device holds the key for it.
    pub fn renew(&mut self, moment: Moment<'_>) -> bool {
        let Role::Main { main, .. } = &self.role else {
            return false;
        };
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
        self.proof.list = DeviceList::sign(&id, issue, devices, main, random);
        true
    }

    /// Another own device saves no keys: `recovery` and `main` are empty.
    pub fn save(&self) -> SavedAccount<Secret, Vec<u8>> {
        let (recovery, main) = match &self.role {
            Role::Main { recovery, main } => (recovery.save(), main.save()),
            Role::Member => (Secret::new(Vec::new()), Secret::new(Vec::new())),
        };
        SavedAccount {
            recovery,
            main,
            proof: self.proof.encode(),
        }
    }

    /// Reads what [`Own::save`] wrote, on the device with this identity.
    ///
    /// # Errors
    /// If it is damaged, or the parts do not belong together.
    pub fn restore(saved: &SavedAccount<&[u8]>, device: Identity) -> Result<Self, CryptoError> {
        let proof = Proof::decode(saved.proof).map_err(|_| CryptoError::Invalid)?;
        if saved.recovery.is_empty() && saved.main.is_empty() {
            return Self::member(proof, device);
        }
        let (recovery, main) = (K::restore(saved.recovery)?, K::restore(saved.main)?);
        let last = proof.terms.last().ok_or(CryptoError::Invalid)?;
        let ours = last.recovery == recovery.public() && last.main == main.public();
        if !ours || !proof.list.has(device) {
            return Err(CryptoError::Invalid);
        }
        Ok(Self {
            role: Role::Main { recovery, main },
            proof,
        })
    }
}
