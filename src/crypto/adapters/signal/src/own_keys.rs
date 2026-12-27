// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Making keys for others, and finding out which of them a message used.

use crate::convert::error;
use crate::public_keys::{self, KeySet};
use crate::saved::Saved;
use alkanet_crypto_core::{CryptoError, Moment, Random};
use libsignal_protocol::PreKeySignalMessage;

impl Saved {
    /// Not a count, because everyone with an invite could read from it how many there are.
    fn unused_number(&self, random: &mut dyn Random) -> u32 {
        loop {
            let mut number = [0; 4];
            random.fill(&mut number);
            let number = u32::from_be_bytes(number);
            let own = &self.single;
            let used = self.reusable.contains(number)
                || own.one_time.contains(number)
                || own.signed.contains(number)
                || own.post_quantum.contains(number);
            if number != 0 && !used {
                return number;
            }
        }
    }

    pub fn create_keys(
        &self,
        moment: &mut Moment<'_>,
        reusable: bool,
    ) -> Result<(KeySet, Vec<u8>), CryptoError> {
        let number = self.unused_number(moment.again().random);
        let own = &self.pair;
        let keys = KeySet::create(number, own, moment).map_err(|e| error(&e))?;
        let public = keys.encode(own.identity_key(), reusable);
        Ok((keys, public.map_err(|e| error(&e))?))
    }

    /// Whether this message would start a session that we do not have yet. It fails if it did so before, and
    /// nobody is expected here.
    pub fn is_new(
        &self,
        message: &PreKeySignalMessage,
        expected: bool,
    ) -> Result<bool, CryptoError> {
        let number = message.signed_pre_key_id().into();
        let reusable = &self.reusable;
        let base_key = message.base_key().serialize();
        match reusable.was_used_by(number, &base_key) {
            true if expected => Ok(false),
            true => Err(CryptoError::Repeated),
            // We delete the other keys when a session starts. Until we answer, its first message is repeated.
            false => Ok(reusable.contains(number) || self.single.signed.contains(number)),
        }
    }

    pub fn withdraw(&mut self, keys: &[u8]) {
        if let Some(number) = public_keys::number(keys) {
            self.single.one_time.remove(number);
            self.single.signed.remove(number);
            self.single.post_quantum.remove(number);
            self.reusable.remove(number);
        }
    }
}
