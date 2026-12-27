// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Which chat something is about. The account for a public address has chats of its own. See ADR-0038.

use alkanet_crypto_core::Identity;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Account {
    Private,
    /// The one with the public address. Nothing connects it with the private one.
    Public,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChatId {
    pub account: Account,
    pub with: Identity,
}
