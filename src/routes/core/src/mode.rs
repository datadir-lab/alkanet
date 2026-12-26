// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Modes and how they compare.

use crate::relay::address;

/// How messages travel. It never changes the encryption. Later entries protect more.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mode {
    /// Straight to the relay, which sees the IP address.
    Fast,
    /// Through Tor.
    #[default]
    Private,
}

impl Mode {
    /// The mode to start with, given our own relay. Without an onion address, we could receive nothing in
    /// private mode.
    #[must_use]
    pub fn for_relay(relay: &str) -> Self {
        if address(relay, Self::Private).is_some() {
            Self::Private
        } else {
            Self::Fast
        }
    }

    /// The mode that applies when several are set, for example by a chat and the app.
    #[must_use]
    pub fn stricter(self, other: Self) -> Self {
        self.max(other)
    }

    /// Whether a route with this mode may carry a message that needs `needed`.
    #[must_use]
    pub fn satisfies(self, needed: Self) -> bool {
        self >= needed
    }

    /// The route to use for a message that needs this mode: the least strict that is strict enough.
    #[must_use]
    pub fn choose(self, routes: &[Self]) -> Option<Self> {
        routes
            .iter()
            .copied()
            .filter(|route| route.satisfies(self))
            .min()
    }
}

#[cfg(test)]
mod tests {
    use super::Mode::{Fast, Private};

    #[test]
    fn the_stricter_mode_applies() {
        assert_eq!(Fast.stricter(Private), Private);
        assert_eq!(Private.stricter(Fast), Private);
        assert_eq!(super::Mode::default(), Private);
    }

    #[test]
    fn only_equal_or_stricter_routes_may_carry_a_message() {
        assert!(Private.satisfies(Fast) && Private.satisfies(Private) && Fast.satisfies(Fast));
        assert!(!Fast.satisfies(Private));
    }
}
