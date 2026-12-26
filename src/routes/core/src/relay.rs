// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Where a relay can be reached. It can have a direct address, an onion address, or both with a comma.

use crate::Mode;

/// An onion service, version 3: 56 letters and digits of Base32.
const NAME: usize = 56;

/// The address of a relay for a route, as host and port, or `None` if this route does not lead there.
///
/// Tor is used only for onion addresses. For others, the last computer in the Tor network would see our
/// requests, and could take over mailboxes (ADR-0026).
#[must_use]
pub fn address(relay: &str, route: Mode) -> Option<&str> {
    let mut addresses = relay.split(',').map(str::trim);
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
    use super::address;
    use crate::Mode::{Fast, Private};
    use alloc::borrow::ToOwned;
    use alloc::format;

    #[test]
    fn a_relay_can_have_an_address_for_each_route() {
        let onion = format!("{}.onion:4600", "a2".repeat(28));
        let both = format!("relay.example:4600, {onion}");
        assert_eq!(address(&both, Fast), Some("relay.example:4600"));
        assert_eq!(address(&both, Private), Some(onion.as_str()));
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
