// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Owners and attackers for tests. Whoever holds a [`Key`] can sign with it, and nobody else can.

pub use crate::keys::{Checker, Key, STEP, STORIES, TRIES};
use alkanet_crypto_core::{Identity, IdentitySigner, PublicKey, Random, Signer};
use alkanet_identity_core::{Account, Device, DeviceList, Issue, Named, Proof, Refused, Term};

pub const NOW: u64 = 1_766_700_000_000;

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

    fn sign(&self, statement: &[u8], random: &mut dyn Random) -> Vec<u8> {
        self.held.sign(statement, random)
    }
}

impl IdentitySigner for Pretender {
    fn identity(&self) -> Identity {
        self.identity.identity()
    }

    fn sign_as_identity(&self, statement: &[u8], random: &mut dyn Random) -> Vec<u8> {
        self.held.sign_as_identity(statement, random)
    }
}

/// The tests do not depend on it: signatures are only compared by what they say.
pub struct NotRandom;

impl Random for NotRandom {
    fn fill(&mut self, bytes: &mut [u8]) {
        bytes.fill(7);
    }
}

pub fn join(account: &PublicKey, device: &(impl IdentitySigner + Signer)) -> Device {
    Device::join(account, device, device, &mut NotRandom)
}

pub fn term(account: &PublicKey, number: u64, [recovery, main]: [Key; 2], signer: Key) -> Term {
    let (recovery, main) = (recovery.public(), main.public());
    let named = Named { recovery, main };
    Term::sign(account, number, named, &signer, &mut NotRandom)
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
        let terms = vec![term(&account, 1, [phrase, main], phrase)];
        Self { account, terms }
    }

    /// Signs a new term with `phrase`.
    pub fn recover(&mut self, phrase: Key, next_phrase: Key, main: Key) {
        let number = self.terms.len() as u64 + 1;
        let next = term(&self.account, number, [next_phrase, main], phrase);
        self.terms.push(next);
    }

    /// A list for the latest term, signed by `main`.
    pub fn list(&self, main: Key, number: u64, at: u64, devices: &[Key]) -> Proof {
        let join = |device: &Key| join(&self.account, device);
        self.list_of(main, number, at, devices.iter().map(join).collect())
    }

    pub fn list_of(&self, main: Key, number: u64, at: u64, devices: Vec<Device>) -> Proof {
        let term = self.terms.len() as u64;
        let issue = Issue { term, number, at };
        Proof {
            terms: self.terms.clone(),
            list: DeviceList::sign(&self.account, issue, devices, &main, &mut NotRandom),
        }
    }
}

pub fn identities(devices: &[Key]) -> Vec<Identity> {
    devices.iter().map(IdentitySigner::identity).collect()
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
