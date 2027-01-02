// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The members of a group, their roles, and the signed changes to them (ADR-0056).

use crate::format;
use alkanet_crypto_core::{PublicKey, Random, Signer, Verifier};
use alloc::vec::Vec;

/// A group has at most this many members, the author included (ADR-0056).
pub const MAX_MEMBERS: usize = 20;

/// Names a group. Chosen at random by its first owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct GroupId(pub [u8; 16]);

/// Chosen at random by the author of a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChangeId(pub [u8; 16]);

/// Names a change: its author and the id they chose. Only the author can sign a change with this name, so
/// nobody else can replace it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChangeKey {
    pub author: PublicKey,
    pub id: ChangeId,
}

/// The roles of ADR-0056. In this version only owners change the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    Owner,
    Admin,
    Moderator,
    Member,
}

/// What a change does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The first change of a group. Its author is the first owner.
    Create,
    /// An owner invites someone. They are a member only after their own [`Kind::Agree`].
    Invite { who: PublicKey, role: Role },
    /// The invited person agrees, signed by that person.
    Agree { invite: ChangeKey },
    /// An owner removes a member. Removing an owner needs the signatures of two other owners.
    Remove { who: PublicKey },
    /// A member leaves, signed by that member.
    Leave,
}

/// A signature over [`Change::statement`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signature {
    pub by: PublicKey,
    pub bytes: Vec<u8>,
}

/// A signed change to the members. The list is the graph of changes, each naming the ones it follows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub group: GroupId,
    pub id: ChangeId,
    /// The changes this one follows, in ascending order, each once.
    pub parents: Vec<ChangeKey>,
    pub kind: Kind,
    /// The author first, then the other signers in ascending order, at most [`MAX_SIGNERS`] in all.
    pub signatures: Vec<Signature>,
}

/// A change before it is signed.
pub struct Draft {
    pub group: GroupId,
    pub id: ChangeId,
    pub parents: Vec<ChangeKey>,
    pub kind: Kind,
}

/// The author and at most two others.
pub const MAX_SIGNERS: usize = 3;

impl Change {
    /// Signs a draft by its author and by `others`, such as the second owner who removes an owner.
    pub fn sign(
        draft: Draft,
        author: &dyn Signer,
        others: &[&dyn Signer],
        random: &mut dyn Random,
    ) -> Self {
        let mut parents = draft.parents;
        parents.sort();
        parents.dedup();
        let mut change = Self {
            group: draft.group,
            id: draft.id,
            parents,
            kind: draft.kind,
            signatures: Vec::new(),
        };
        let mut signers: Vec<&dyn Signer> = others.to_vec();
        signers.sort_by_key(|signer| signer.public());
        signers.insert(0, author);
        let statement = change.statement_by(&author.public());
        for signer in signers {
            let bytes = signer.sign(&statement, random);
            change.signatures.push(Signature {
                by: signer.public(),
                bytes,
            });
        }
        change
    }

    /// The author, who signed first.
    #[must_use]
    pub fn author(&self) -> Option<&PublicKey> {
        self.signatures.first().map(|signature| &signature.by)
    }

    /// The name of this change, if it has an author.
    #[must_use]
    pub fn key(&self) -> Option<ChangeKey> {
        self.author().map(|author| ChangeKey {
            author: author.clone(),
            id: self.id,
        })
    }

    /// Whether the change has its one form and every signature on it is valid.
    #[must_use]
    pub fn is_signed(&self, verifier: &dyn Verifier) -> bool {
        let Some(author) = self.author() else {
            return false;
        };
        let statement = self.statement_by(author);
        format::is_canonical(self)
            && self
                .signatures
                .iter()
                .all(|signature| verifier.is_signed(&signature.by, &statement, &signature.bytes))
    }

    /// What each signer signs: a fixed text, the group, the id, the author, the kind and the parents.
    #[must_use]
    pub fn statement_by(&self, author: &PublicKey) -> Vec<u8> {
        format::statement(self, author)
    }
}
