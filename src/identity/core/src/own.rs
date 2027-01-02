// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Our own account, on its main device or on one of its other devices.

use crate::card::{Card, Shown};
use crate::device::Device;
use crate::meeting::Introduction;
use crate::statement::{DeviceList, Issue, Named, Proof, Term};
use alkanet_crypto_core::{
    AccountKey, CryptoError, Identity, IdentitySigner, Moment, PublicKey, Random,
};
use alkanet_envelope_core::Known;

use alloc::vec;
use alloc::vec::Vec;

/// The private keys of an account, if this is its main device, and the proof that others need.
pub struct Own<K> {
    pub(crate) role: Role<K>,
    pub(crate) proof: Proof,
}

/// Only the main device holds the keys that sign. Another device of the account can never sign a list.
pub(crate) enum Role<K> {
    Main {
        /// Stays on this device until it can be written down, see the spec about several devices.
        recovery: K,
        main: K,
    },
    Member,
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

    /// Signs what strangers see at our public address. Only the main device can, so `None` on another device.
    pub fn card(&self, shown: Shown, random: &mut dyn Random) -> Option<Card> {
        let main = self.main()?;
        Some(Card::sign(self.proof.clone(), shown, main, random))
    }

    pub(crate) const fn main(&self) -> Option<&K> {
        match &self.role {
            Role::Main { main, .. } => Some(main),
            Role::Member => None,
        }
    }

    /// Our newest list, as events name it.
    pub const fn known(&self) -> Known {
        self.proof.known()
    }

    /// Another own device saves no keys: `recovery` and `main` are empty.
    pub fn save(&self) -> SavedAccount<Vec<u8>> {
        let (recovery, main) = match &self.role {
            Role::Main { recovery, main } => (recovery.save(), main.save()),
            Role::Member => (Vec::new(), Vec::new()),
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
