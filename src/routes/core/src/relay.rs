// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Where a relay can be reached, as `addresses#key`. It can have a direct address, an onion address, or both with
//! a comma. The key has 64 digits.

use crate::Mode;
use alloc::format;
use alloc::string::String;
use core::fmt::Write;

/// An onion service, version 3: 56 letters and digits of Base32.
const NAME: usize = 56;

/// The public key of a relay, from its address. Requests are encrypted with it (ADR-0027).
#[must_use]
pub fn key(relay: &str) -> Option<[u8; 32]> {
    read_key(relay.rsplit_once('#')?.1)
}

/// The address that people enter, made of host and port, or several of them, and the key.
#[must_use]
pub fn with_key(addresses: &str, key: [u8; 32]) -> String {
    format!("{addresses}#{}", write_key(&key))
}

/// A key as 64 digits from 0 to f.
#[must_use]
pub fn write_key(key: &[u8; 32]) -> String {
    let mut text = String::new();
    for byte in key {
        write!(text, "{byte:02x}").expect("text can always grow");
    }
    text
}

/// Reads what [`write_key`] wrote.
#[must_use]
pub fn read_key(text: &str) -> Option<[u8; 32]> {
    let text = text.trim();
    let digits = text.bytes().all(|digit| digit.is_ascii_hexdigit());
    if text.len() != 64 || !digits {
        return None;
    }
    let mut key = [0; 32];
    for (index, byte) in key.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * index..2 * index + 2], 16).ok()?;
    }
    Some(key)
}

/// The address of a relay for a route, as host and port, or `None` if this route does not lead there. Nothing
/// leads to a relay without a key.
///
/// Tor is used only for onion addresses. For others, the last computer in the Tor network would see our
/// requests, and could take over mailboxes (ADR-0026).
#[must_use]
pub fn address(relay: &str, route: Mode) -> Option<&str> {
    key(relay)?;
    let (addresses, _) = relay.rsplit_once('#')?;
    let mut addresses = addresses.split(',').map(str::trim);
    addresses.find(|address| match route {
        Mode::Fast => !address.is_empty() && !is_onion(address),
        Mode::Private => is_valid_onion(address),
    })
}

/// Also true for damaged ones. Looking them up would tell the network whom we want to reach.
fn is_onion(address: &str) -> bool {
    let host = address.rsplit_once(':').map_or(address, |(host, _)| host);
    let last = host.trim_end_matches('.').rsplit('.').next();
    last.is_some_and(|last| last.eq_ignore_ascii_case("onion"))
}

fn is_valid_onion(address: &str) -> bool {
    let Some((host, port)) = address.rsplit_once(':') else {
        return false;
    };
    let Some(name) = host.strip_suffix(".onion") else {
        return false;
    };
    let allowed = |letter: u8| letter.is_ascii_lowercase() || (b'2'..=b'7').contains(&letter);
    // Names in front of the service, such as `a.b.onion`, contain a dot and are refused with this.
    name.len() == NAME && name.bytes().all(allowed) && port.parse().is_ok_and(|port: u16| port != 0)
}

#[cfg(test)]
mod tests {
    use super::{key, read_key, with_key, write_key};
    use crate::Mode::{Fast, Private};
    use alloc::borrow::ToOwned;
    use alloc::format;

    const KEY: [u8; 32] = [0xA5; 32];

    fn address(addresses: &str, route: crate::Mode) -> Option<alloc::string::String> {
        super::address(&with_key(addresses, KEY), route).map(ToOwned::to_owned)
    }

    #[test]
    fn a_relay_without_a_whole_key_is_not_used() {
        let whole = with_key("relay.example:4600", KEY);
        assert_eq!(key(&whole), Some(KEY));
        assert_eq!(super::address(&whole, Fast), Some("relay.example:4600"));
        assert_eq!(read_key(&write_key(&KEY)), Some(KEY));
        let digits = write_key(&KEY);
        for damaged in [
            "relay.example:4600".to_owned(),
            whole[..whole.len() - 1].to_owned(),
            format!("{whole}a"),
            format!("relay.example:4600#{}", digits.replacen("a5", "+5", 1)),
            format!("relay.example:4600#{}", digits.replacen("a5", "ü", 1)),
            format!("relay.example:4600{digits}"),
        ] {
            assert_eq!(key(&damaged), None, "{damaged}");
            assert_eq!(super::address(&damaged, Fast), None, "{damaged}");
        }
    }

    #[test]
    fn a_relay_can_have_an_address_for_each_route() {
        let onion = format!("{}.onion:4600", "a2".repeat(28));
        let both = format!("relay.example:4600, {onion}");
        assert_eq!(address(&both, Fast), Some("relay.example:4600".to_owned()));
        assert_eq!(address(&both, Private), Some(onion.clone()));
        assert_eq!(address("relay.example:4600", Private), None);
        assert_eq!(address(&onion, Fast), None);
        assert_eq!(address("", Fast), None);
    }

    /// Someone could put such an address into an invite, to see who looks it up.
    #[test]
    fn an_onion_address_is_never_used_directly() {
        let name = "a2".repeat(28);
        for host in ["x.onion", "x.ONION", "x.onion.", "a.b.Onion.."] {
            for relay in [format!("{host}:4600"), host.to_owned()] {
                assert_eq!(address(&relay, Fast), None, "{relay}");
                assert_eq!(address(&relay, Private), None, "{relay}");
            }
        }
        for relay in [
            format!("{name}.onion"),
            format!("{name}.onion:0"),
            format!("{name}.onion:x"),
            format!("x.{name}.onion:4600"),
            format!("{}1.onion:4600", &name[1..]),
            format!("{name}.onion.example:4600"),
        ] {
            assert_eq!(address(&relay, Private), None, "{relay}");
        }
    }
}
