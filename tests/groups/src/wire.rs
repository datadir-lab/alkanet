// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What model devices send each other.

use crate::change::Id;
use crate::codec::{Reader, Writer};
use crate::people::Person;

/// Everything one device sends another in one go.
#[derive(Debug)]
pub(crate) struct Bundle {
    pub from: Person,
    pub to: Person,
    /// Changes to the members, in an order that can be applied.
    pub changes: Vec<Vec<u8>>,
    /// Texts for `to` only. A stand-in for one encrypted copy per member (ADR-0056).
    pub copies: Vec<Vec<u8>>,
    /// The newest changes `from` has. Not signed: it only decides what is sent again.
    pub heads: Vec<Id>,
    /// The texts `from` has, which confirms the copies.
    pub texts: Vec<Id>,
}

pub(crate) enum Wire {
    /// One change, as drafted and published.
    Change(Vec<u8>),
    Bundle(Bundle),
}

impl Wire {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Writer::default();
        match self {
            Self::Change(bytes) => {
                out.u8(1);
                out.bytes(bytes);
            }
            Self::Bundle(bundle) => {
                out.u8(2);
                out.u16(bundle.from.0);
                out.u16(bundle.to.0);
                out.list(&bundle.changes, |out, bytes| out.bytes(bytes));
                out.list(&bundle.copies, |out, bytes| out.bytes(bytes));
                out.list(&bundle.heads, |out, id| out.u64(id.0));
                out.list(&bundle.texts, |out, id| out.u64(id.0));
            }
        }
        out.0
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let mut input = Reader(bytes);
        let wire = match input.u8()? {
            1 => Self::Change(input.bytes()?),
            2 => Self::Bundle(Bundle {
                from: Person(input.u16()?),
                to: Person(input.u16()?),
                changes: input.list(Reader::bytes)?,
                copies: input.list(Reader::bytes)?,
                heads: input.list(|input| input.u64().map(Id))?,
                texts: input.list(|input| input.u64().map(Id))?,
            }),
            _ => return None,
        };
        input.is_empty().then_some(wire)
    }
}
