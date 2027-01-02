// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Commands to move to another relay, and to see who has moved. See ADR-0073.

use crate::obey::said;
use alkanet_crypto_core::Identity;
use alkanet_crypto_signal::SignalSessions;
use alkanet_messaging_driver::Device;

#[derive(Debug, PartialEq, Eq)]
pub enum Moving {
    /// Move to another relay, where this device receives from now on.
    Relay { relay: String },
    /// How far a move to another relay has come.
    Progress,
}

impl Moving {
    pub fn parse(word: &str, rest: &str) -> Option<Self> {
        match word {
            "moves" if rest.is_empty() => Some(Self::Progress),
            "relay" if !rest.is_empty() && !rest.contains(' ') => Some(Self::Relay {
                relay: rest.to_owned(),
            }),
            _ => None,
        }
    }

    pub fn obey(&self, device: &Device<SignalSessions>) -> String {
        match self {
            Self::Relay { relay } => {
                let result = device.act(|client, moment| client.move_relay(relay, moment));
                said(result, format!("relay {relay}"))
            }
            Self::Progress => progress(device),
        }
    }
}

/// Says which contacts still write to an old relay after a move.
fn progress(device: &Device<SignalSessions>) -> String {
    device.act(|client, _| {
        let Some(progress) = client.moves() else {
            return "moved all contacts".to_owned();
        };
        let name = |identity: &Identity| client.contacts()[identity].name.clone();
        let waiting: Vec<String> = progress.waiting.iter().map(name).collect();
        let all = progress.moved.len() + progress.waiting.len();
        let done = progress.moved.len();
        format!(
            "moved {done} of {all} contacts, waiting for: {}",
            waiting.join(", ")
        )
    })
}

#[cfg(test)]
mod tests {
    use super::Moving;

    #[test]
    fn understands_the_moving_commands() {
        assert_eq!(Moving::parse("moves", ""), Some(Moving::Progress));
        let relay = "relay.example:4600#00".to_owned();
        assert_eq!(
            Moving::parse("relay", &relay),
            Some(Moving::Relay { relay })
        );
        assert_eq!(Moving::parse("relay", ""), None);
        assert_eq!(Moving::parse("relay", "a b"), None);
    }
}
