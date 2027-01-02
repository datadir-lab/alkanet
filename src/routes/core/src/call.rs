// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The route of a call (ADR-0069): only through Tor to the relay's onion address, whatever the mode of the chat.
//! Without it, the call does not start. It never moves to a weaker route (ADR-0013).

use crate::mode::Mode;
use crate::relay::address;

/// The address that a call reaches the relay at, or `None` if the relay has no onion address. Then the screen
/// says why, and the call does not start.
#[must_use]
pub fn call_address(relay: &str) -> Option<&str> {
    address(relay, Mode::Private)
}

#[cfg(test)]
mod tests {
    use super::call_address;
    use crate::relay::with_key;

    const ONION: &str = "abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcd.onion:1";

    #[test]
    fn a_call_never_leaves_tor() {
        let both = with_key(&["192.0.2.1:1", ONION].join(","), [7; 32]);
        assert_eq!(call_address(&both), Some(ONION));
        let direct_only = with_key("192.0.2.1:1", [7; 32]);
        assert_eq!(call_address(&direct_only), None);
    }

    #[test]
    fn a_relay_without_a_key_takes_no_call() {
        assert_eq!(call_address(ONION), None);
    }
}
