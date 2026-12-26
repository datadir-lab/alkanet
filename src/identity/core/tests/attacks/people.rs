// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Keys, owners and attackers for tests. Whoever holds a [`Key`] can sign with it, and nobody else can.

use alkanet_crypto_core::{DeviceSigner, Identity, PublicKey, Signer, Verifier};
use alkanet_identity_core::{Account, Device, DeviceList, Issue, Proof, Refused, Term};

pub const NOW: u64 = 1_766_700_000_000;

/// A key pair without real cryptography. The signature repeats the statement, so any change is noticed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key(pub u8);

fn signature(kind: u8, key: u8, statement: &[u8]) -> Vec<u8> {
    [&[kind, key], statement].concat()
}

impl Signer for Key {
    fn public(&self) -> PublicKey {
        PublicKey(vec![self.0; 4])
    }

    fn sign(&self, statement: &[u8]) -> Vec<u8> {
        signature(1, self.0, statement)
    }
}

impl DeviceSigner for Key {
    fn identity(&self) -> Identity {
        Identity([self.0; 33])
    }

    fn sign_as_identity(&self, statement: &[u8]) -> Vec<u8> {
        signature(2, self.0, statement)
    }
}

/// A device that claims an identity and a key, but holds only one of them.
pub struct Pretender {
    pub identity: Key,
    pub key: Key,
    pub held: Key,
}

impl Signer for Pretender {
    fn public(&self) -> PublicKey {
        self.key.public()
    }

    fn sign(&self, statement: &[u8]) -> Vec<u8> {
        self.held.sign(statement)
    }
}

impl DeviceSigner for Pretender {
    fn identity(&self) -> Identity {
        self.identity.identity()
    }

    fn sign_as_identity(&self, statement: &[u8]) -> Vec<u8> {
        self.held.sign_as_identity(statement)
    }
}

pub struct Checker;

impl Verifier for Checker {
    fn is_signed(&self, by: &PublicKey, statement: &[u8], found: &[u8]) -> bool {
        by.0.len() == 4
            && by.0.iter().all(|byte| *byte == by.0[0])
            && found == signature(1, by.0[0], statement)
    }

    fn is_signed_by_identity(&self, by: Identity, statement: &[u8], found: &[u8]) -> bool {
        by.0 == [by.0[0]; 33] && found == signature(2, by.0[0], statement)
    }
}

/// Someone who changes an account. The owner and an attacker use the same functions, with the keys they have.
#[derive(Clone, Debug)]
pub struct Hand {
    pub account: PublicKey,
    pub terms: Vec<Term>,
}

impl Hand {
    /// Creates an account whose first main device is `main`.
    pub fn create(phrase: Key, main: Key) -> Self {
        let account = phrase.public();
        let term = Term::sign(&account, 1, phrase.public(), main.public(), &phrase);
        Self {
            account,
            terms: vec![term],
        }
    }

    /// Signs a new term with `phrase`.
    pub fn recover(&mut self, phrase: Key, next_phrase: Key, main: Key) {
        let number = self.terms.len() as u64 + 1;
        let (recovery, main) = (next_phrase.public(), main.public());
        self.terms
            .push(Term::sign(&self.account, number, recovery, main, &phrase));
    }

    /// A list for the latest term, signed by `main`.
    pub fn list(&self, main: Key, number: u64, at: u64, devices: &[Key]) -> Proof {
        let join = |device: &Key| Device::join(&self.account, device);
        self.list_of(main, number, at, devices.iter().map(join).collect())
    }

    pub fn list_of(&self, main: Key, number: u64, at: u64, devices: Vec<Device>) -> Proof {
        let term = self.terms.len() as u64;
        let issue = Issue { term, number, at };
        Proof {
            terms: self.terms.clone(),
            list: DeviceList::sign(&self.account, issue, devices, &main),
        }
    }
}

pub fn identities(devices: &[Key]) -> Vec<Identity> {
    devices.iter().map(DeviceSigner::identity).collect()
}

/// Someone who knows an account from a trusted invite.
pub fn contact(owner: &Hand, proof: Proof) -> Account {
    Account::meet(owner.account.clone(), proof, NOW, &Checker).expect("the owner's proof is valid")
}

pub const PHRASE: Key = Key(1);
pub const PHONE: Key = Key(2);
pub const LAPTOP: Key = Key(3);
pub const NEW_PHRASE: Key = Key(4);
pub const NEW_PHONE: Key = Key(5);
/// Keys that the attacker made.
pub const EVIL: Key = Key(200);
pub const EVIL_PHRASE: Key = Key(201);

/// The owner has a phone, which is the main device, and a laptop. Ben knows both.
pub fn owner_and_ben() -> (Hand, Account) {
    let owner = Hand::create(PHRASE, PHONE);
    let ben = contact(&owner, owner.list(PHONE, 1, NOW, &[PHONE, LAPTOP]));
    (owner, ben)
}

/// Ben refuses `proof`, and knows the same as before.
pub fn refuses(ben: &mut Account, proof: Proof, reason: Refused) {
    let before = ben.proof().clone();
    assert_eq!(ben.learn(proof, NOW, &Checker), Err(reason));
    assert_eq!(ben.proof(), &before);
}
