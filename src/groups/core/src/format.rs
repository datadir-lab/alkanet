// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The bytes of a member list, as `docs/protocol/message-format.md` says under "Group members". Every list
//! has exactly one form, so that two clients that agree on the changes agree on the bytes (ADR-0064).

use crate::members::{Change, ChangeId, ChangeKey, GroupId, Kind, MAX_SIGNERS, Role, Signature};
use alkanet_crypto_core::PublicKey;
use alloc::vec::Vec;

/// The version of this format.
pub const VERSION: u8 = 1;
/// Put in front of every signed statement, so that it means nothing elsewhere.
pub const CONTEXT: &[u8] = b"alkanet group change 1";
/// At most this many parents: a change follows the heads its author knew.
pub const MAX_PARENTS: usize = 32;
/// At most this many bytes in a signature. ADR-0024 signatures have 5,357.
pub const MAX_SIGNATURE: usize = 8_192;
/// At most this many changes in one list.
pub const MAX_CHANGES: usize = 1_024;

/// Why bytes are not a member list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatError {
    /// Too short, too long or with bytes left over.
    Length,
    /// A version this client does not know.
    Version,
    /// A value outside its range, or out of order.
    Invalid,
}

/// The bytes of a list of changes.
///
/// # Errors
/// If the list or a change breaks a limit above, or has a second form.
pub fn encode_list(changes: &[Change]) -> Result<Vec<u8>, FormatError> {
    let count = u16::try_from(changes.len()).map_err(|_| FormatError::Length)?;
    if changes.len() > MAX_CHANGES || !changes.iter().all(is_canonical) {
        return Err(FormatError::Invalid);
    }
    let mut out = Vec::new();
    out.push(VERSION);
    out.extend_from_slice(&count.to_be_bytes());
    for change in changes {
        write_change(&mut out, change);
    }
    Ok(out)
}

/// Reads what [`encode_list`] wrote. Untrusted bytes: it refuses anything else and never panics.
///
/// # Errors
/// If the bytes are not exactly one form of a list.
pub fn decode_list(bytes: &[u8]) -> Result<Vec<Change>, FormatError> {
    let mut reader = Reader(bytes);
    if reader.byte()? != VERSION {
        return Err(FormatError::Version);
    }
    let count = usize::from(u16::from_be_bytes(reader.array()?));
    if count > MAX_CHANGES {
        return Err(FormatError::Invalid);
    }
    let mut changes = Vec::new();
    for _ in 0..count {
        let change = read_change(&mut reader)?;
        if !is_canonical(&change) {
            return Err(FormatError::Invalid);
        }
        changes.push(change);
    }
    if reader.0.is_empty() {
        Ok(changes)
    } else {
        Err(FormatError::Length)
    }
}

/// Whether a change has its one form: parents ascending and at most [`MAX_PARENTS`], one to
/// [`MAX_SIGNERS`] signers, the others after the author in ascending order, and keys and signatures in range.
#[must_use]
pub fn is_canonical(change: &Change) -> bool {
    let signatures = &change.signatures;
    let others = signatures.get(1..).unwrap_or_default();
    let keys_fit = |key: &PublicKey| (1..=usize::from(u8::MAX)).contains(&key.0.len());
    (1..=MAX_SIGNERS).contains(&signatures.len())
        && change.parents.len() <= MAX_PARENTS
        && change.parents.windows(2).all(|pair| pair[0] < pair[1])
        && others.windows(2).all(|pair| pair[0].by < pair[1].by)
        && others.iter().all(|other| other.by != signatures[0].by)
        && signatures.iter().all(|signature| {
            keys_fit(&signature.by) && (1..=MAX_SIGNATURE).contains(&signature.bytes.len())
        })
        && change.parents.iter().all(|parent| keys_fit(&parent.author))
        && match &change.kind {
            Kind::Invite { who, .. } | Kind::Remove { who } => keys_fit(who),
            Kind::Agree { invite } => keys_fit(&invite.author),
            Kind::Create | Kind::Leave => true,
        }
}

/// What the signers of a change sign.
#[must_use]
pub fn statement(change: &Change, author: &PublicKey) -> Vec<u8> {
    let mut out = CONTEXT.to_vec();
    write_unsigned(&mut out, change);
    write_key(&mut out, author);
    out
}

fn write_change(out: &mut Vec<u8>, change: &Change) {
    write_unsigned(out, change);
    // `is_canonical` keeps these counts and lengths in range.
    out.push(u8::try_from(change.signatures.len()).unwrap_or(u8::MAX));
    for signature in &change.signatures {
        write_key(out, &signature.by);
        let length = u16::try_from(signature.bytes.len()).unwrap_or(u16::MAX);
        out.extend_from_slice(&length.to_be_bytes());
        out.extend_from_slice(&signature.bytes);
    }
}

fn write_unsigned(out: &mut Vec<u8>, change: &Change) {
    out.extend_from_slice(&change.group.0);
    out.extend_from_slice(&change.id.0);
    match &change.kind {
        Kind::Create => out.push(0),
        Kind::Invite { who, role } => {
            out.push(1);
            write_key(out, who);
            out.push(*role as u8);
        }
        Kind::Agree { invite } => {
            out.push(2);
            write_change_key(out, invite);
        }
        Kind::Remove { who } => {
            out.push(3);
            write_key(out, who);
        }
        Kind::Leave => out.push(4),
    }
    out.push(u8::try_from(change.parents.len()).unwrap_or(u8::MAX));
    for parent in &change.parents {
        write_change_key(out, parent);
    }
}

fn write_change_key(out: &mut Vec<u8>, key: &ChangeKey) {
    write_key(out, &key.author);
    out.extend_from_slice(&key.id.0);
}

fn write_key(out: &mut Vec<u8>, key: &PublicKey) {
    out.push(u8::try_from(key.0.len()).unwrap_or(u8::MAX));
    out.extend_from_slice(&key.0);
}

fn read_change(reader: &mut Reader<'_>) -> Result<Change, FormatError> {
    let group = GroupId(reader.array()?);
    let id = ChangeId(reader.array()?);
    let kind = match reader.byte()? {
        0 => Kind::Create,
        1 => Kind::Invite {
            who: reader.key()?,
            role: role(reader.byte()?)?,
        },
        2 => Kind::Agree {
            invite: reader.change_key()?,
        },
        3 => Kind::Remove { who: reader.key()? },
        4 => Kind::Leave,
        _ => return Err(FormatError::Invalid),
    };
    let mut parents = Vec::new();
    for _ in 0..reader.byte()? {
        parents.push(reader.change_key()?);
    }
    let mut signatures = Vec::new();
    for _ in 0..reader.byte()? {
        let by = reader.key()?;
        let length = usize::from(u16::from_be_bytes(reader.array()?));
        signatures.push(Signature {
            by,
            bytes: reader.take(length)?.to_vec(),
        });
    }
    Ok(Change {
        group,
        id,
        parents,
        kind,
        signatures,
    })
}

fn role(byte: u8) -> Result<Role, FormatError> {
    match byte {
        0 => Ok(Role::Owner),
        1 => Ok(Role::Admin),
        2 => Ok(Role::Moderator),
        3 => Ok(Role::Member),
        _ => Err(FormatError::Invalid),
    }
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], FormatError> {
        if count > self.0.len() {
            return Err(FormatError::Length);
        }
        let (taken, rest) = self.0.split_at(count);
        self.0 = rest;
        Ok(taken)
    }

    fn byte(&mut self) -> Result<u8, FormatError> {
        Ok(self.take(1)?[0])
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], FormatError> {
        self.take(N)?.try_into().map_err(|_| FormatError::Length)
    }

    fn key(&mut self) -> Result<PublicKey, FormatError> {
        let length = usize::from(self.byte()?);
        Ok(PublicKey(self.take(length)?.to_vec()))
    }

    fn change_key(&mut self) -> Result<ChangeKey, FormatError> {
        Ok(ChangeKey {
            author: self.key()?,
            id: ChangeId(self.array()?),
        })
    }
}
