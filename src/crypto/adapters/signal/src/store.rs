// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Sessions in memory. The library's own store cannot delete any.

use async_trait::async_trait;
use libsignal_protocol::{ProtocolAddress, SessionRecord, SessionStore, SignalProtocolError};
use std::collections::HashMap;

#[derive(Default)]
pub struct Store(HashMap<ProtocolAddress, SessionRecord>);

impl Store {
    pub fn get(&self, with: &ProtocolAddress) -> Option<&SessionRecord> {
        self.0.get(with)
    }

    pub fn insert(&mut self, with: ProtocolAddress, session: SessionRecord) {
        self.0.insert(with, session);
    }

    pub fn remove(&mut self, with: &ProtocolAddress) {
        self.0.remove(with);
    }
}

#[async_trait(?Send)]
impl SessionStore for Store {
    async fn load_session(
        &self,
        with: &ProtocolAddress,
    ) -> Result<Option<SessionRecord>, SignalProtocolError> {
        Ok(self.get(with).cloned())
    }

    async fn store_session(
        &mut self,
        with: &ProtocolAddress,
        session: &SessionRecord,
    ) -> Result<(), SignalProtocolError> {
        self.insert(with.clone(), session.clone());
        Ok(())
    }
}
