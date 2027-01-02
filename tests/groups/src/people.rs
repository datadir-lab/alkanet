// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The people in a test, their roles, and stand-ins for their signatures.

use std::collections::BTreeMap;
use test_support::random::Random;

/// A person with one device.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Person(pub u16);

pub const ANA: Person = Person(1);
pub const BEN: Person = Person(2);
pub const CAI: Person = Person(3);
pub const DAN: Person = Person(4);
pub const EVE: Person = Person(5);
pub const FAY: Person = Person(6);
pub const GUS: Person = Person(7);
pub const HAL: Person = Person(8);
pub const IVY: Person = Person(9);

/// Someone whose key nobody knows.
pub const STRANGER: Person = Person(99);

/// Roles in a group, lowest first, so that `Owner > Admin`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Role {
    Member,
    Moderator,
    Admin,
    Owner,
}

impl Role {
    pub(crate) const fn code(self) -> u8 {
        match self {
            Self::Member => 0,
            Self::Moderator => 1,
            Self::Admin => 2,
            Self::Owner => 3,
        }
    }

    pub(crate) const fn from_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::Member),
            1 => Some(Self::Moderator),
            2 => Some(Self::Admin),
            3 => Some(Self::Owner),
            _ => None,
        }
    }
}

/// FNV-1a. A stand-in for hashes and signatures in a model without cryptography; never use it for keys.
pub(crate) fn digest(parts: &[&[u8]]) -> u64 {
    let mut hash: u64 = 0xCBF2_9CE4_8422_2325;
    for part in parts {
        for byte in *part {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0100_0000_01B3);
        }
        hash = hash.rotate_left(17) ^ 0xFF;
    }
    hash
}

/// What a device can sign with. A stand-in: the secret is a number from the seed.
#[derive(Clone, Debug)]
pub struct Signer {
    pub person: Person,
    secret: u64,
}

impl Signer {
    #[must_use]
    pub fn sign(&self, bytes: &[u8]) -> u64 {
        digest(&[&self.secret.to_le_bytes(), bytes])
    }
}

/// Everyone whose signatures the devices can check.
///
/// A stand-in for public keys: checking uses the secrets, so only honest model devices hold it. Attacks in
/// the exam never get it.
#[derive(Clone, Debug, Default)]
pub struct Keyring(BTreeMap<Person, u64>);

impl Keyring {
    /// Gives each person a secret from `random`, and returns the ring with each person's signer.
    pub fn new(random: &mut Random, people: &[Person]) -> (Self, Vec<Signer>) {
        let signers: Vec<Signer> = people
            .iter()
            .map(|person| Signer {
                person: *person,
                secret: random.next_u64(),
            })
            .collect();
        let ring = signers.iter().map(|s| (s.person, s.secret)).collect();
        (Self(ring), signers)
    }

    /// A signer that is not in any ring.
    pub fn stranger(random: &mut Random) -> Signer {
        Signer {
            person: STRANGER,
            secret: random.next_u64(),
        }
    }

    #[must_use]
    pub fn verify(&self, person: Person, bytes: &[u8], signature: u64) -> bool {
        self.0
            .get(&person)
            .is_some_and(|secret| digest(&[&secret.to_le_bytes(), bytes]) == signature)
    }
}
