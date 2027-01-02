// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What travels inside the chat about a call. These are ordinary chat messages, sealed in the Signal session,
//! so nothing about a call leaves the chat before the other side answers.

use alkanet_crypto_core::CALL_SECRET;
use alloc::vec::Vec;

/// Bytes of the one-time token with which both sides meet at the relay.
pub const MEETING_TOKEN: usize = 32;

/// Names one call. It is random.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CallId(pub [u8; 16]);

/// One message about a call.
#[derive(Clone, PartialEq, Eq)]
pub enum Signal {
    /// The caller wants to talk. It carries the caller's secret and the token for the relay.
    Offer {
        id: CallId,
        secret: [u8; CALL_SECRET],
        token: [u8; MEETING_TOKEN],
    },
    /// The other side accepted, with its own secret.
    Answer {
        id: CallId,
        secret: [u8; CALL_SECRET],
    },
    /// Either side ended the call, or the caller gave up before an answer.
    HangUp { id: CallId },
}

/// The bytes cannot be a signal about a call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SignalError;

const OFFER: u8 = 1;
const ANSWER: u8 = 2;
const HANG_UP: u8 = 3;

impl Signal {
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        match self {
            Self::Offer { id, secret, token } => [&[OFFER], &id.0[..], secret, token].concat(),
            Self::Answer { id, secret } => [&[ANSWER], &id.0[..], secret].concat(),
            Self::HangUp { id } => [&[HANG_UP], &id.0[..]].concat(),
        }
    }

    /// # Errors
    /// If the kind is unknown or the length does not fit the kind.
    pub fn decode(bytes: &[u8]) -> Result<Self, SignalError> {
        let (&kind, rest) = bytes.split_first().ok_or(SignalError)?;
        let (id, rest) = rest.split_first_chunk::<16>().ok_or(SignalError)?;
        let id = CallId(*id);
        match (kind, rest.len()) {
            (OFFER, 64) => {
                let (secret, token) = rest.split_at(CALL_SECRET);
                Ok(Self::Offer {
                    id,
                    secret: secret.try_into().map_err(|_| SignalError)?,
                    token: token.try_into().map_err(|_| SignalError)?,
                })
            }
            (ANSWER, CALL_SECRET) => Ok(Self::Answer {
                id,
                secret: rest.try_into().map_err(|_| SignalError)?,
            }),
            (HANG_UP, 0) => Ok(Self::HangUp { id }),
            _ => Err(SignalError),
        }
    }

    /// The call this signal belongs to.
    #[must_use]
    pub fn id(&self) -> CallId {
        match self {
            Self::Offer { id, .. } | Self::Answer { id, .. } | Self::HangUp { id } => *id,
        }
    }
}
