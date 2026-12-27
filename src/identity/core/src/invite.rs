// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! An invite for one person.

use crate::text;
use alkanet_crypto_core::PublicKey;
use alkanet_envelope_core::{Address, FormatError, Reader, Writer};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// 1 did not name an account, and 2 had no end.
const VERSION: u8 = 3;
const PREFIX: &str = "alkanet:";

/// Lets one person write to us. Whoever uses it first gets in, so it is sent over a trusted channel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invite {
    /// The relay with our mailbox, with its key.
    pub relay: String,
    /// A mailbox made only for this person.
    pub address: Address,
    /// Public keys to start an encrypted session.
    pub keys: Vec<u8>,
    /// Who made it.
    pub account: PublicKey,
    /// When it stops working, in milliseconds since 1970.
    pub expires_at: u64,
}

impl Invite {
    /// One line of text that survives being copied into other apps.
    #[must_use]
    pub fn to_text(&self) -> String {
        let bytes = Writer::new()
            .byte(VERSION)
            .fixed(&self.address.0)
            .sized(self.relay.as_bytes())
            .sized(&self.keys)
            .sized(&self.account.0)
            .number(self.expires_at)
            .finish();
        format!("{PREFIX}{}", text::encode(&bytes))
    }

    /// Reads an invite. Spaces and line breaks are ignored, because some apps add them.
    ///
    /// # Errors
    /// If the text is not exactly one invite.
    pub fn from_text(text: &str) -> Result<Self, FormatError> {
        let text: String = text.split_whitespace().collect();
        let encoded = text.strip_prefix(PREFIX).ok_or(FormatError::Invalid)?;
        let bytes = text::decode(encoded).ok_or(FormatError::Invalid)?;
        let mut reader = Reader::new(&bytes);
        reader.version(VERSION)?;
        let invite = Self {
            address: Address(reader.fixed()?),
            relay: reader.text()?,
            keys: reader.sized()?.to_vec(),
            account: PublicKey(reader.sized()?.to_vec()),
            expires_at: reader.number()?,
        };
        reader.end()?;
        Ok(invite)
    }
}

#[cfg(test)]
mod tests {
    use super::Invite;
    use alkanet_crypto_core::PublicKey;
    use alkanet_envelope_core::{Address, FormatError};
    use alloc::string::ToString;
    use alloc::vec::Vec;

    fn invite() -> Invite {
        Invite {
            relay: "relay.example:4600".to_string(),
            address: Address([7; 32]),
            keys: (0..=255).collect(),
            account: PublicKey([9; 32].to_vec()),
            expires_at: 1_766_700_000_000,
        }
    }

    #[test]
    fn survives_being_copied() {
        let text = invite().to_text();
        assert!(text.starts_with("alkanet:"));
        assert_eq!(Invite::from_text(&text), Ok(invite()));
        let lines: Vec<&str> = text.split_inclusive('A').collect();
        assert_eq!(Invite::from_text(&lines.join("\r\n ")), Ok(invite()));
    }

    #[test]
    fn rejects_anything_else() {
        let text = invite().to_text();
        let newer = text.replacen("alkanet:Aw", "alkanet:BA", 1);
        let older = text.replacen("alkanet:Aw", "alkanet:Ag", 1);
        assert_ne!(text, newer);
        for (text, error) in [
            ("", FormatError::Invalid),
            ("https://example.org", FormatError::Invalid),
            (&text[1..], FormatError::Invalid),
            (&text[..text.len() - 3], FormatError::WrongLength),
            (&text.replace('A', "+"), FormatError::Invalid),
            (&newer, FormatError::UnknownVersion(4)),
            (&older, FormatError::UnknownVersion(2)),
        ] {
            assert_eq!(Invite::from_text(text), Err(error), "{text}");
        }
    }
}
