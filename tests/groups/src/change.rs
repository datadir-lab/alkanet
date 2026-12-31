// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Signed changes to a group, texts, and the messages that carry them.

use crate::codec::{Reader, Writer};
use crate::people::{Keyring, Person, Role, Signer, digest};

/// The hash of all bytes of a change, signatures included.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Id(pub u64);

/// What someone asks the group to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Add(Person),
    Remove(Person),
    Promote(Person, Role),
    Demote(Person, Role),
    Leave,
}

/// Everything a change can be, including the first one and texts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Body {
    Create,
    Act(Action),
    Text(String),
}

/// What the author of a new change had seen, and when.
pub(crate) struct Context {
    pub seen: Vec<Id>,
    pub seen_texts: Vec<Id>,
    pub made_at: u64,
}

/// A change, signed by everyone in `signers`. The first signer is its author.
#[derive(Clone, Debug)]
pub(crate) struct Change {
    pub signers: Vec<Person>,
    /// The changes to the members that the authors had seen. Texts are never named here.
    pub seen: Vec<Id>,
    /// The texts that the author had seen, so that a removal can tell which texts came before it.
    pub seen_texts: Vec<Id>,
    /// Ignored by the rules; only the wrong model reads it.
    pub made_at: u64,
    pub body: Body,
    pub signatures: Vec<u64>,
}

impl Change {
    /// A change by `signer`, with room for the signatures of `cosigners`.
    pub fn new(signer: &Signer, cosigners: &[Person], context: Context, body: Body) -> Self {
        let mut signers = vec![signer.person];
        signers.extend_from_slice(cosigners);
        let mut change = Self {
            signatures: vec![0; signers.len()],
            signers,
            seen: context.seen,
            seen_texts: context.seen_texts,
            made_at: context.made_at,
            body,
        };
        change.sign(signer);
        change
    }

    /// Fills the place of `signer`, if it has one.
    pub fn sign(&mut self, signer: &Signer) {
        let unsigned = self.unsigned();
        if let Some(place) = self
            .signers
            .iter()
            .position(|person| *person == signer.person)
        {
            self.signatures[place] = signer.sign(&unsigned);
        }
    }

    pub fn author(&self) -> Person {
        self.signers[0]
    }

    pub fn id(&self) -> Id {
        Id(digest(&[&self.encode()]))
    }

    /// True if every signer signed exactly these bytes, and nobody signed twice.
    pub fn verified(&self, keys: &Keyring) -> bool {
        let unsigned = self.unsigned();
        let mut sorted = self.signers.clone();
        sorted.sort_unstable();
        sorted.dedup();
        !self.signers.is_empty()
            && sorted.len() == self.signers.len()
            && self.signatures.len() == self.signers.len()
            && self
                .signers
                .iter()
                .zip(&self.signatures)
                .all(|(person, signature)| keys.verify(*person, &unsigned, *signature))
    }

    fn unsigned(&self) -> Vec<u8> {
        let mut out = Writer::default();
        out.list(&self.signers, |out, person| out.u16(person.0));
        out.list(&self.seen, |out, id| out.u64(id.0));
        out.list(&self.seen_texts, |out, id| out.u64(id.0));
        out.u64(self.made_at);
        write_body(&mut out, &self.body);
        out.0
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = Writer(self.unsigned());
        out.list(&self.signatures, |out, signature| out.u64(*signature));
        out.0
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let mut input = Reader(bytes);
        let ids = |input: &mut Reader| input.list(|input| input.u64().map(Id));
        let change = Self {
            signers: input.list(|input| input.u16().map(Person))?,
            seen: ids(&mut input)?,
            seen_texts: ids(&mut input)?,
            made_at: input.u64()?,
            body: read_body(&mut input)?,
            signatures: input.list(Reader::u64)?,
        };
        input.is_empty().then_some(change)
    }
}

fn write_body(out: &mut Writer, body: &Body) {
    let target = |out: &mut Writer, code, person: &Person| {
        out.u8(code);
        out.u16(person.0);
    };
    match body {
        Body::Create => out.u8(0),
        Body::Act(Action::Add(person)) => target(out, 1, person),
        Body::Act(Action::Remove(person)) => target(out, 2, person),
        Body::Act(Action::Promote(person, role)) => {
            target(out, 3, person);
            out.u8(role.code());
        }
        Body::Act(Action::Demote(person, role)) => {
            target(out, 4, person);
            out.u8(role.code());
        }
        Body::Act(Action::Leave) => out.u8(5),
        Body::Text(text) => {
            out.u8(6);
            out.bytes(text.as_bytes());
        }
    }
}

fn read_body(input: &mut Reader) -> Option<Body> {
    let code = input.u8()?;
    let act = Body::Act;
    Some(match code {
        0 => Body::Create,
        1 => act(Action::Add(Person(input.u16()?))),
        2 => act(Action::Remove(Person(input.u16()?))),
        3 | 4 => {
            let person = Person(input.u16()?);
            let role = Role::from_code(input.u8()?)?;
            act(if code == 3 {
                Action::Promote(person, role)
            } else {
                Action::Demote(person, role)
            })
        }
        5 => act(Action::Leave),
        6 => Body::Text(String::from_utf8(input.bytes()?).ok()?),
        _ => return None,
    })
}
