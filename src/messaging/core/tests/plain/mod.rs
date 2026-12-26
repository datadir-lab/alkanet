// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Sessions without encryption, for testing the rules around them.

use alkanet_crypto_core::{CryptoError, Identity, Moment, Random, Sessions};

/// Counts up, so that every address and event ID differs.
pub struct Counter(pub u8);

impl Random for Counter {
    fn fill(&mut self, bytes: &mut [u8]) {
        self.0 += 1;
        bytes.fill(self.0);
    }
}

/// Puts the sender in front of the event instead of encrypting it.
pub struct Plain(pub Identity);

impl Sessions for Plain {
    fn me(&self) -> Identity {
        self.0
    }

    fn publish_keys(&mut self, _: Moment<'_>) -> Result<Vec<u8>, CryptoError> {
        Ok(self.0.0.to_vec())
    }

    fn owner(&self, keys: &[u8]) -> Result<Identity, CryptoError> {
        keys.try_into()
            .map(Identity)
            .map_err(|_| CryptoError::Invalid)
    }

    fn start(&mut self, keys: &[u8], _: Moment<'_>) -> Result<Identity, CryptoError> {
        self.owner(keys)
    }

    fn seal(&mut self, _: Identity, event: &[u8], _: Moment<'_>) -> Result<Vec<u8>, CryptoError> {
        Ok([&self.0.0, event].concat())
    }

    fn open(
        &mut self,
        from: Option<Identity>,
        sealed: &[u8],
        _: Moment<'_>,
    ) -> Result<(Identity, Vec<u8>), CryptoError> {
        let (sender, event) = sealed.split_at_checked(33).ok_or(CryptoError::Invalid)?;
        let sender = self.owner(sender)?;
        if from.is_some_and(|from| from != sender) {
            return Err(CryptoError::Invalid);
        }
        Ok((sender, event.to_vec()))
    }

    fn safety_number(&self, _: Identity) -> Result<String, CryptoError> {
        Ok(String::new())
    }

    fn save(&self) -> Result<Vec<u8>, CryptoError> {
        Ok(self.0.0.to_vec())
    }

    fn restore(saved: &[u8]) -> Result<Self, CryptoError> {
        Self(Identity([0; 33])).owner(saved).map(Self)
    }

    fn save_session(&self, _: Identity) -> Result<Vec<u8>, CryptoError> {
        Ok(Vec::new())
    }

    fn restore_session(&mut self, _: Identity, _: &[u8]) -> Result<(), CryptoError> {
        Ok(())
    }

    fn forget(&mut self, _: Identity) {}
}
