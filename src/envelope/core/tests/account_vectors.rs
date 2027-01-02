// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Committed bytes of an account in parts. If this fails, old and new versions no longer understand each other.

use alkanet_envelope_core::{Body, Event, EventId, Joining, split};
use std::fmt::Write;

const AT: u64 = 0x0000_019B_5A2C_8D00;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").expect("text grows");
        text
    })
}

/// Kind 28: an account in two parts. The whole is the kind 5 and the account, and its SHA-256 is in each part.
#[test]
fn an_account_in_parts_keeps_its_bytes() {
    let id = EventId(std::array::from_fn(|index| u8::try_from(index).unwrap()));
    let whole = Body::Account(vec![1, 2, 3]);
    let parts = split(&whole, EventId([0xaa; 16])).unwrap();
    let start = "0000005601000102030405060708090a0b0c0d0e0f0000019b5a2c8d00\
                 1c00000000\
                 00000034aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\
                 9cde9054b5b1b34d9872547e6787275cd8712d877bf298aea96a8eb6204fa96c";
    let mut joining = Joining::new(&parts[0]);
    for (part, end) in parts.into_iter().zip(["00020501", "01020203"]) {
        let body = Body::AccountPart(part.clone());
        let encoded = Event {
            id,
            at: AT,
            lists: None,
            chain: None,
            body,
        }
        .encode()
        .unwrap();
        assert_eq!(encoded.len(), 65_536);
        assert_eq!(hex(&encoded).trim_end_matches('0'), format!("{start}{end}"));
        let joined = joining.add(part).unwrap();
        assert_eq!(joined.is_some(), end == "01020203");
    }
}
