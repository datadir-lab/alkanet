// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Private one-time keys, kept until someone starts a session with them.

use async_trait::async_trait;
use libsignal_protocol::{
    KyberPreKeyId, KyberPreKeyRecord, KyberPreKeyStore, PreKeyId, PreKeyRecord, PreKeyStore,
    PublicKey, SignalProtocolError, SignedPreKeyId, SignedPreKeyRecord, SignedPreKeyStore,
};
use std::collections::BTreeMap;

/// The private keys that the library looks into when someone starts a session.
#[derive(Default)]
pub struct Stores {
    pub one_time: Keys<PreKeyRecord>,
    pub signed: Keys<SignedPreKeyRecord>,
    pub post_quantum: Keys<KyberPreKeyRecord>,
}

type Result<T> = std::result::Result<T, SignalProtocolError>;

/// Keys of one kind by number.
pub struct Keys<T>(BTreeMap<u32, T>);

impl<T> Default for Keys<T> {
    fn default() -> Self {
        Self(BTreeMap::new())
    }
}

impl<T: Clone> Keys<T> {
    pub fn insert(&mut self, number: u32, key: T) {
        self.0.insert(number, key);
    }

    pub fn remove(&mut self, number: u32) {
        self.0.remove(&number);
    }

    pub fn contains(&self, number: u32) -> bool {
        self.0.contains_key(&number)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = (&u32, &T)> {
        self.0.iter()
    }

    fn get(&self, number: u32, missing: SignalProtocolError) -> Result<T> {
        self.0.get(&number).cloned().ok_or(missing)
    }
}

#[async_trait(?Send)]
impl PreKeyStore for Keys<PreKeyRecord> {
    async fn get_pre_key(&self, id: PreKeyId) -> Result<PreKeyRecord> {
        self.get(id.into(), SignalProtocolError::InvalidPreKeyId)
    }

    async fn save_pre_key(&mut self, id: PreKeyId, record: &PreKeyRecord) -> Result<()> {
        self.insert(id.into(), record.clone());
        Ok(())
    }

    async fn remove_pre_key(&mut self, id: PreKeyId) -> Result<()> {
        self.remove(id.into());
        Ok(())
    }
}

#[async_trait(?Send)]
impl SignedPreKeyStore for Keys<SignedPreKeyRecord> {
    async fn get_signed_pre_key(&self, id: SignedPreKeyId) -> Result<SignedPreKeyRecord> {
        self.get(id.into(), SignalProtocolError::InvalidSignedPreKeyId)
    }

    async fn save_signed_pre_key(
        &mut self,
        id: SignedPreKeyId,
        record: &SignedPreKeyRecord,
    ) -> Result<()> {
        self.insert(id.into(), record.clone());
        Ok(())
    }
}

#[async_trait(?Send)]
impl KyberPreKeyStore for Keys<KyberPreKeyRecord> {
    async fn get_kyber_pre_key(&self, id: KyberPreKeyId) -> Result<KyberPreKeyRecord> {
        self.get(id.into(), SignalProtocolError::InvalidKyberPreKeyId)
    }

    async fn save_kyber_pre_key(
        &mut self,
        id: KyberPreKeyId,
        record: &KyberPreKeyRecord,
    ) -> Result<()> {
        self.insert(id.into(), record.clone());
        Ok(())
    }

    async fn mark_kyber_pre_key_used(
        &mut self,
        id: KyberPreKeyId,
        _signed: SignedPreKeyId,
        _base: &PublicKey,
    ) -> Result<()> {
        self.remove(id.into());
        Ok(())
    }
}
