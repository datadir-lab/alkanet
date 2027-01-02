// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What clients and relays say to each other, see `docs/protocol/relay.md`.

use crate::meetings::Token;
use alkanet_envelope_core::{Address, FormatError, MAX_ENVELOPE, Reader, Writer};
use alloc::vec::Vec;
use core::fmt;

const VERSION: u8 = 1;

/// The largest encoded request or response, also when it is encrypted.
pub const MAX_MESSAGE: usize = MAX_ENVELOPE + 200;

/// Opens a mailbox for reading. Only its owner knows it.
#[derive(Clone, Copy)]
pub struct Secret(pub [u8; 32]);

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Secret(..)")
    }
}

impl PartialEq for Secret {
    /// Takes equally long wherever the difference is, so that timing does not help to guess it.
    fn eq(&self, other: &Self) -> bool {
        let pairs = self.0.iter().zip(&other.0);
        pairs.fold(0, |difference, (a, b)| difference | (a ^ b)) == 0
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    /// Creates a mailbox, or confirms that this one is ours.
    Open { address: Address, secret: Secret },
    /// Drops off an encoded envelope at the address it names.
    Drop { envelope: Vec<u8> },
    /// Asks for the oldest envelope, after deleting the one numbered `done`.
    Next {
        address: Address,
        secret: Secret,
        done: Option<u64>,
    },
    /// Puts up a card at our mailbox, instead of the one before. An empty one takes it down.
    Show {
        address: Address,
        secret: Secret,
        card: Vec<u8>,
    },
    /// Asks for the card at a mailbox. Anyone who knows the address can do that.
    Look { address: Address },
    /// Joins a call. After [`Response::Met`], the connection carries only frames of a call.
    Meet { token: Token },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Response {
    Done,
    Envelope {
        number: u64,
        envelope: Vec<u8>,
    },
    Empty,
    Refused(Refusal),
    Card {
        card: Vec<u8>,
    },
    /// The other side of the call arrived. Frames follow in both directions.
    Met,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// There is no such mailbox, the secret is wrong, or there is no card. The relay does not say which.
    NoAccess,
    /// The mailbox or the relay is full.
    Full,
    Expired,
    Malformed,
}

impl Request {
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let writer = Writer::new().byte(VERSION);
        match self {
            Self::Open { address, secret } => writer.byte(1).fixed(&address.0).fixed(&secret.0),
            Self::Drop { envelope } => writer.byte(2).sized(envelope),
            Self::Next {
                address,
                secret,
                done,
            } => {
                let writer = writer.byte(3).fixed(&address.0).fixed(&secret.0);
                match done {
                    None => writer.byte(0),
                    Some(number) => writer.byte(1).number(*number),
                }
            }
            Self::Show {
                address,
                secret,
                card,
            } => {
                let writer = writer.byte(4).fixed(&address.0).fixed(&secret.0);
                writer.sized(card)
            }
            Self::Look { address } => writer.byte(5).fixed(&address.0),
            Self::Meet { token } => writer.byte(6).fixed(&token.0),
        }
        .finish()
    }

    /// # Errors
    /// If the bytes are not exactly one request.
    pub fn decode(bytes: &[u8]) -> Result<Self, FormatError> {
        let mut reader = Reader::new(bytes);
        reader.version(VERSION)?;
        let request = match reader.byte()? {
            1 => Self::Open {
                address: Address(reader.fixed()?),
                secret: Secret(reader.fixed()?),
            },
            2 => Self::Drop {
                envelope: reader.sized()?.to_vec(),
            },
            3 => Self::Next {
                address: Address(reader.fixed()?),
                secret: Secret(reader.fixed()?),
                done: match reader.byte()? {
                    0 => None,
                    1 => Some(reader.number()?),
                    _ => return Err(FormatError::Invalid),
                },
            },
            4 => Self::Show {
                address: Address(reader.fixed()?),
                secret: Secret(reader.fixed()?),
                card: reader.sized()?.to_vec(),
            },
            5 => Self::Look {
                address: Address(reader.fixed()?),
            },
            6 => Self::Meet {
                token: Token(reader.fixed()?),
            },
            _ => return Err(FormatError::Invalid),
        };
        reader.end()?;
        Ok(request)
    }
}

impl Response {
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let writer = Writer::new().byte(VERSION);
        match self {
            Self::Done => writer.byte(1),
            Self::Envelope { number, envelope } => writer.byte(2).number(*number).sized(envelope),
            Self::Empty => writer.byte(3),
            Self::Refused(Refusal::NoAccess) => writer.byte(4),
            Self::Refused(Refusal::Full) => writer.byte(5),
            Self::Refused(Refusal::Expired) => writer.byte(6),
            Self::Refused(Refusal::Malformed) => writer.byte(7),
            Self::Card { card } => writer.byte(8).sized(card),
            Self::Met => writer.byte(9),
        }
        .finish()
    }

    /// # Errors
    /// If the bytes are not exactly one response.
    pub fn decode(bytes: &[u8]) -> Result<Self, FormatError> {
        let mut reader = Reader::new(bytes);
        reader.version(VERSION)?;
        let response = match reader.byte()? {
            1 => Self::Done,
            2 => Self::Envelope {
                number: reader.number()?,
                envelope: reader.sized()?.to_vec(),
            },
            3 => Self::Empty,
            4 => Self::Refused(Refusal::NoAccess),
            5 => Self::Refused(Refusal::Full),
            6 => Self::Refused(Refusal::Expired),
            7 => Self::Refused(Refusal::Malformed),
            8 => Self::Card {
                card: reader.sized()?.to_vec(),
            },
            9 => Self::Met,
            _ => return Err(FormatError::Invalid),
        };
        reader.end()?;
        Ok(response)
    }
}

#[cfg(test)]
mod tests {
    use super::{Refusal, Request, Response, Secret, Token};
    use alkanet_envelope_core::Address;
    use alloc::{format, vec};

    #[test]
    fn requests_survive_a_round_trip_and_nothing_shorter_is_accepted() {
        let (address, secret) = (Address([1; 32]), Secret([2; 32]));
        for request in [
            Request::Open { address, secret },
            Request::Drop {
                envelope: vec![3; 5],
            },
            Request::Next {
                address,
                secret,
                done: None,
            },
            Request::Next {
                address,
                secret,
                done: Some(7),
            },
            Request::Show {
                address,
                secret,
                card: vec![4; 5],
            },
            Request::Look { address },
            Request::Meet {
                token: Token([5; 32]),
            },
        ] {
            let bytes = request.encode();
            assert_eq!(Request::decode(&bytes), Ok(request));
            for end in 0..bytes.len() {
                assert!(Request::decode(&bytes[..end]).is_err());
            }
            assert!(Request::decode(&[bytes.as_slice(), &[0]].concat()).is_err());
        }
    }

    #[test]
    fn responses_survive_a_round_trip() {
        for response in [
            Response::Done,
            Response::Envelope {
                number: 9,
                envelope: vec![1, 2],
            },
            Response::Empty,
            Response::Refused(Refusal::NoAccess),
            Response::Refused(Refusal::Full),
            Response::Refused(Refusal::Expired),
            Response::Refused(Refusal::Malformed),
            Response::Card { card: vec![5; 3] },
            Response::Met,
        ] {
            assert_eq!(Response::decode(&response.encode()), Ok(response));
        }
        assert!(Response::decode(&[1, 99]).is_err() && Response::decode(&[2, 1]).is_err());
    }

    #[test]
    fn secrets_are_compared_whole_and_never_printed() {
        let mut other = [2; 32];
        other[31] = 3;
        assert!(Secret([2; 32]) == Secret([2; 32]) && Secret([2; 32]) != Secret(other));
        assert_eq!(format!("{:?}", Secret([2; 32])), "Secret(..)");
    }
}
