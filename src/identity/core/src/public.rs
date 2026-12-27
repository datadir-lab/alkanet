// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! An address that everyone may know. See ADR-0038.

use crate::text;
use alkanet_crypto_core::PublicKey;
use alkanet_envelope_core::{Address, FormatError, Reader, Writer};
use alloc::format;
use alloc::string::String;

const VERSION: u8 = 1;
const PREFIX: &str = "alkanet-public:";

/// Lets anyone ask someone for a chat. It names the account, so it never leads to anyone else.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublicAddress {
    /// The relay with the mailbox, with its key.
    pub relay: String,
    /// The mailbox where the [`crate::Card`] is, and which takes requests.
    pub address: Address,
    pub account: PublicKey,
}

impl PublicAddress {
    /// One line of text that survives being copied into other apps.
    #[must_use]
    pub fn to_text(&self) -> String {
        let bytes = Writer::new()
            .byte(VERSION)
            .fixed(&self.address.0)
            .sized(self.relay.as_bytes())
            .sized(&self.account.0)
            .finish();
        format!("{PREFIX}{}", text::encode(&bytes))
    }

    /// Reads an address. Spaces and line breaks are ignored, because some apps add them.
    ///
    /// # Errors
    /// If the text is not exactly one public address.
    pub fn from_text(text: &str) -> Result<Self, FormatError> {
        let text: String = text.split_whitespace().collect();
        let encoded = text.strip_prefix(PREFIX).ok_or(FormatError::Invalid)?;
        let bytes = text::decode(encoded).ok_or(FormatError::Invalid)?;
        let mut reader = Reader::new(&bytes);
        reader.version(VERSION)?;
        let public = Self {
            address: Address(reader.fixed()?),
            relay: reader.text()?,
            account: PublicKey(reader.sized()?.to_vec()),
        };
        reader.end()?;
        Ok(public)
    }
}

#[cfg(test)]
mod tests {
    use super::PublicAddress;
    use crate::Invite;
    use alkanet_crypto_core::PublicKey;
    use alkanet_envelope_core::Address;
    use alloc::string::ToString;

    #[test]
    fn survives_being_copied_and_is_no_invite() {
        let public = PublicAddress {
            relay: "relay.example:4600".to_string(),
            address: Address([7; 32]),
            account: PublicKey([9; 32].to_vec()),
        };
        let text = public.to_text();
        assert_eq!(PublicAddress::from_text(&text), Ok(public.clone()));
        let spaced = text.replace('A', " A\r\n");
        assert_eq!(PublicAddress::from_text(&spaced), Ok(public));
        assert!(Invite::from_text(&text).is_err());
        assert!(PublicAddress::from_text(&text[..text.len() - 3]).is_err());
        assert!(PublicAddress::from_text(&text.replace("-public", "")).is_err());
    }
}
