// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Keys of one call, see ADR-0057. Each direction has its own key, and a frame counter makes every nonce new.

use crate::CryptoError;
use alloc::vec::Vec;

/// Random bytes that each side puts into the chat: the caller into the offer, the other side into the answer.
pub const CALL_SECRET: usize = 32;

/// Bytes that sealing adds to a frame.
pub const FRAME_TAG: usize = 16;

/// Which side of a call we are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Caller,
    Callee,
}

/// Seals the frames that we send in one call.
pub trait FrameSealer {
    /// Seals frame number `counter`. Each counter is used once.
    ///
    /// # Errors
    /// If the key cannot be used.
    fn seal(&self, counter: u64, frame: &[u8]) -> Result<Vec<u8>, CryptoError>;
}

/// Opens the frames that the other side sends in one call.
pub trait FrameOpener {
    /// # Errors
    /// If the frame was changed, has another counter, or is from another call or direction.
    fn open(&self, counter: u64, sealed: &[u8]) -> Result<Vec<u8>, CryptoError>;
}
