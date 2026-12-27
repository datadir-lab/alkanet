// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Commands about our own name, and who knows it. See ADR-0036.

use crate::command::split;
use crate::obey::{said, with_contact};
use alkanet_crypto_signal::SignalSessions;
use alkanet_messaging_core::Contact;
use alkanet_messaging_driver::Device;

#[derive(Debug, PartialEq, Eq)]
pub enum Naming {
    List,
    Rename { ours: String },
    Tell { name: String, ours: String },
}

impl Naming {
    pub fn parse(word: &str, rest: &str) -> Option<Self> {
        let (name, ours) = split(rest);
        match word {
            "names" if rest.is_empty() => Some(Self::List),
            "rename" if !rest.is_empty() => Some(Self::Rename {
                ours: rest.to_owned(),
            }),
            "tell" if !name.is_empty() => Some(Self::Tell {
                name: name.to_owned(),
                ours: ours.to_owned(),
            }),
            _ => None,
        }
    }

    pub fn obey(&self, device: &Device<SignalSessions>) -> String {
        match self {
            Self::List => list(device),
            Self::Rename { ours } => {
                device.act(|client, _| client.rename(ours));
                format!("renamed {ours}. Nobody was told")
            }
            Self::Tell { name, ours } => with_contact(device, name, |identity| {
                let told = device.act(|client, moment| client.tell_name(identity, ours, moment));
                said(told, format!("told {name} {ours}"))
            }),
        }
    }
}

fn list(device: &Device<SignalSessions>) -> String {
    let known = |contact: &Contact| match contact.told.as_deref() {
        None => format!("{}: maybe an earlier one", contact.name),
        Some("") => format!("{}: none", contact.name),
        Some(told) => format!("{}: {told}", contact.name),
    };
    let all = device.act(|client, _| client.contacts().values().map(known).collect::<Vec<_>>());
    format!("names {}", all.join(", "))
}

#[cfg(test)]
mod tests {
    use super::Naming;

    #[test]
    fn names_can_have_spaces_and_be_taken_back() {
        let ours = "Ana K.".to_owned();
        let rename = Naming::Rename { ours };
        assert_eq!(Naming::parse("rename", "Ana K."), Some(rename));
        assert_eq!(Naming::parse("names", ""), Some(Naming::List));
        for ours in ["", "Ana K."] {
            let (name, ours) = ("Ben".to_owned(), ours.to_owned());
            let line = format!("{name} {ours}");
            let tell = Naming::Tell { name, ours };
            assert_eq!(Naming::parse("tell", line.trim()), Some(tell));
        }
    }
}
