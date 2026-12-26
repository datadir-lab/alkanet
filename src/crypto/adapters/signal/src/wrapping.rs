// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Hides who writes from relays. The library's messages show the sender's key and a counter.
//!
//! The wrapping is HPKE (RFC 9180) to the recipient's identity key. It protects only this metadata, and
//! has no forward secrecy and no post-quantum protection. The message inside has both.

use alkanet_crypto_core::CryptoError;
use libsignal_protocol::{
    CiphertextMessage, IdentityKey, IdentityKeyPair, PreKeySignalMessage, SignalMessage,
};
use signal_crypto::{SimpleHpkeReceiver, SimpleHpkeSender};

/// Version and algorithms of sealed messages.
const SUITE: u8 = 1;
const PURPOSE: &[u8] = b"Alkanet sealed message 1";
const FIRST: u8 = 1;
const LATER: u8 = 2;

pub enum Message {
    /// Starts a session, and is sent until the other side answers.
    First(PreKeySignalMessage),
    Later(SignalMessage),
}

pub fn wrap(to: &IdentityKey, message: &CiphertextMessage) -> Result<Vec<u8>, CryptoError> {
    let kind = match message {
        CiphertextMessage::PreKeySignalMessage(_) => FIRST,
        CiphertextMessage::SignalMessage(_) => LATER,
        _ => return Err(CryptoError::Invalid),
    };
    let inside = [&[kind], message.serialize()].concat();
    let wrapped = to.public_key().seal(PURPOSE, &[SUITE], &inside);
    let wrapped = wrapped.map_err(|_| CryptoError::Invalid)?;
    Ok([[SUITE].as_slice(), &wrapped].concat())
}

pub fn unwrap(me: &IdentityKeyPair, sealed: &[u8]) -> Result<Message, CryptoError> {
    let [SUITE, wrapped @ ..] = sealed else {
        return Err(CryptoError::Invalid);
    };
    let inside = me.private_key().open(PURPOSE, &[SUITE], wrapped);
    let inside = inside.map_err(|_| CryptoError::Invalid)?;
    let message = match inside.as_slice() {
        [FIRST, message @ ..] => PreKeySignalMessage::try_from(message).map(Message::First),
        [LATER, message @ ..] => SignalMessage::try_from(message).map(Message::Later),
        _ => return Err(CryptoError::Invalid),
    };
    message.map_err(|_| CryptoError::Invalid)
}
