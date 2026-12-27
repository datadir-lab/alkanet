// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What we know about who a contact is.

use alkanet_crypto_core::{Identity, PublicKey};
use alkanet_envelope_core::{FormatError, Reader, Writer};
use alkanet_identity_core::{Account, Meeting};
use alloc::vec::Vec;

/// Whether a contact is who we think.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// They used our invite, and we have not agreed yet. Nothing is sent, and nothing more is fetched.
    Requested,
    /// Their device has not shown its account yet.
    Unconfirmed,
    /// Their device belongs to one account. Whose account it is, only comparing safety numbers can tell.
    Confirmed,
    /// Their account contradicts itself, or does not list this device any more. Nothing is sent.
    Blocked,
}

#[derive(Debug)]
pub enum Who {
    /// The chat is from before there were accounts.
    Earlier,
    /// The invite named an account. Its keys are kept until that account shows itself.
    Invited {
        account: PublicKey,
        keys: Vec<u8>,
    },
    Known(Account),
}

/// Stands for our own account in chats from before there were accounts, which have no keys to sign.
pub static NOBODY: PublicKey = PublicKey(Vec::new());

impl Who {
    pub fn standing(&self, device: Identity) -> Standing {
        match self {
            Self::Earlier | Self::Invited { .. } => Standing::Unconfirmed,
            Self::Known(account) if account.key_of(device).is_some() => Standing::Confirmed,
            Self::Known(_) => Standing::Blocked,
        }
    }

    /// The account that this contact has, or claims to have.
    pub const fn account(&self) -> Option<&PublicKey> {
        match self {
            Self::Earlier => None,
            Self::Invited { account, .. } => Some(account),
            Self::Known(account) => Some(account.id()),
        }
    }

    /// What this contact's introduction has to match, or `None` if we know the account already.
    pub fn meeting<'a>(&'a self, me: &'a PublicKey, with: Identity) -> Option<Meeting<'a>> {
        let (me, keys, expected) = match self {
            Self::Earlier => (&NOBODY, &[][..], None),
            Self::Invited { account, keys } => (me, keys.as_slice(), Some(account)),
            Self::Known(_) => return None,
        };
        Some(Meeting {
            me,
            keys,
            with,
            expected,
        })
    }

    pub fn write(&self, writer: Writer) -> Writer {
        match self {
            Self::Earlier => writer.byte(0),
            Self::Invited { account, keys } => writer.byte(1).sized(&account.0).sized(keys),
            Self::Known(account) => writer.byte(2).sized(&account.save()),
        }
    }

    pub fn read(value: &mut Reader<'_>) -> Result<Self, FormatError> {
        // This is how contacts were saved before there were accounts.
        if value.is_empty() {
            return Ok(Self::Earlier);
        }
        match value.byte()? {
            0 => Ok(Self::Earlier),
            1 => Ok(Self::Invited {
                account: PublicKey(value.sized()?.to_vec()),
                keys: value.sized()?.to_vec(),
            }),
            2 => Account::restore(value.sized()?).map(Self::Known),
            _ => Err(FormatError::Invalid),
        }
    }
}
