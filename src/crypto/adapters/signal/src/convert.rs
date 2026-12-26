// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Translates between our types and the library's.

use alkanet_crypto_core::{CryptoError, Identity};
use libsignal_protocol::{DeviceId, IdentityKey, ProtocolAddress, SignalProtocolError};
use std::fmt::Write;
use std::pin::pin;
use std::task::{Context, Poll, Waker};
use std::time::{Duration, SystemTime};

/// Runs a library call. Our key stores are in memory, so it never has to wait.
pub fn run<T>(call: impl Future<Output = T>) -> T {
    match pin!(call).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(result) => result,
        Poll::Pending => unreachable!("stores in memory never wait"),
    }
}

pub fn error(error: &SignalProtocolError) -> CryptoError {
    match error {
        SignalProtocolError::SessionNotFound(_) => CryptoError::NoSession,
        SignalProtocolError::DuplicatedMessage(..) => CryptoError::Repeated,
        _ => CryptoError::Invalid,
    }
}

pub fn time(milliseconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_millis(milliseconds)
}

pub fn identity(key: &IdentityKey) -> Result<Identity, CryptoError> {
    let bytes = <[u8; 33]>::try_from(&*key.serialize());
    bytes.map(Identity).map_err(|_| CryptoError::Invalid)
}

pub fn key(identity: Identity) -> Result<IdentityKey, CryptoError> {
    IdentityKey::decode(&identity.0).map_err(|_| CryptoError::Invalid)
}

/// The library files sessions under a name. We use the key itself, so no name can point to another key.
pub fn address(identity: Identity) -> ProtocolAddress {
    let mut name = String::new();
    for byte in identity.0 {
        write!(name, "{byte:02x}").expect("text can always grow");
    }
    ProtocolAddress::new(name, DeviceId::new(1).expect("1 is a valid device"))
}
