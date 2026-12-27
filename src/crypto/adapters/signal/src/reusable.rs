// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Private keys with which any number of people can start a session, until they are withdrawn. See ADR-0038.

use crate::keys::Stores;
use crate::saved::small;
use alkanet_envelope_core::{FormatError, Reader, Writer};
use libsignal_protocol::{
    GenericSignedPreKey, KyberPreKeyRecord, SignalProtocolError, SignedPreKeyRecord,
};
use std::collections::{BTreeMap, BTreeSet};

struct Set {
    signed: SignedPreKeyRecord,
    post_quantum: KyberPreKeyRecord,
    /// The keys of everyone who started a session. Otherwise a relay could repeat a request that we declined.
    seen: BTreeSet<Vec<u8>>,
}

/// Key sets by number.
#[derive(Default)]
pub struct Reusable(BTreeMap<u32, Set>);

impl Reusable {
    pub fn insert(
        &mut self,
        number: u32,
        signed: SignedPreKeyRecord,
        post_quantum: KyberPreKeyRecord,
    ) {
        let seen = BTreeSet::new();
        let set = Set {
            signed,
            post_quantum,
            seen,
        };
        self.0.insert(number, set);
    }

    pub fn remove(&mut self, number: u32) {
        self.0.remove(&number);
    }

    pub fn contains(&self, number: u32) -> bool {
        self.0.contains_key(&number)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Copies of one set, because the library deletes the keys that it used.
    pub fn stores(&self, number: u32) -> Option<Stores> {
        let set = self.0.get(&number)?;
        let mut stores = Stores::default();
        stores.signed.insert(number, set.signed.clone());
        stores.post_quantum.insert(number, set.post_quantum.clone());
        Some(stores)
    }

    pub fn was_used_by(&self, number: u32, base_key: &[u8]) -> bool {
        let set = self.0.get(&number);
        set.is_some_and(|set| set.seen.contains(base_key))
    }

    pub fn mark_used_by(&mut self, number: u32, base_key: &[u8]) {
        if let Some(set) = self.0.get_mut(&number) {
            set.seen.insert(base_key.to_vec());
        }
    }

    pub fn write(&self, writer: Writer) -> Result<Writer, SignalProtocolError> {
        let mut writer = writer.number(self.0.len() as u64);
        for (number, set) in &self.0 {
            writer = writer
                .number((*number).into())
                .sized(&set.signed.serialize()?)
                .sized(&set.post_quantum.serialize()?)
                .number(set.seen.len() as u64);
            writer = set
                .seen
                .iter()
                .fold(writer, |writer, key| writer.sized(key));
        }
        Ok(writer)
    }

    pub fn read(reader: &mut Reader<'_>) -> Result<Self, FormatError> {
        let mut sets = Self::default();
        for _ in 0..reader.number()? {
            let number = small(reader)?;
            let signed = SignedPreKeyRecord::deserialize(reader.sized()?);
            let post_quantum = KyberPreKeyRecord::deserialize(reader.sized()?);
            let (Ok(signed), Ok(post_quantum)) = (signed, post_quantum) else {
                return Err(FormatError::Invalid);
            };
            sets.insert(number, signed, post_quantum);
            for _ in 0..reader.number()? {
                sets.mark_used_by(number, reader.sized()?);
            }
        }
        Ok(sets)
    }
}
