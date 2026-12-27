// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Commands to introduce two contacts, and to meet people through contacts. See ADR-0037.

use crate::command::split;
use crate::obey::{said, with_contact};
use alkanet_crypto_core::Identity;
use alkanet_crypto_signal::SignalSessions;
use alkanet_messaging_core::{Contact, Names};
use alkanet_messaging_driver::Device;

#[derive(Debug, PartialEq, Eq)]
pub enum Introducing {
    List,
    /// The two contacts, and what the other one is told for each.
    Introduce {
        contacts: [String; 2],
        words: [String; 2],
    },
    Meet {
        friend: String,
        name: String,
        ours: String,
    },
    Ignore {
        friend: String,
    },
}

impl Introducing {
    pub fn parse(word: &str, rest: &str) -> Option<Self> {
        let words: Vec<_> = rest.split_whitespace().map(str::to_owned).collect();
        match (word, words.as_slice()) {
            ("suggestions", []) => Some(Self::List),
            ("introduce", [first, second, of_first, of_second]) => Some(Self::Introduce {
                contacts: [first.clone(), second.clone()],
                words: [of_first.clone(), of_second.clone()],
            }),
            ("meet", [friend, name, ..]) => Some(Self::Meet {
                friend: friend.clone(),
                name: name.clone(),
                ours: split(split(rest).1).1.to_owned(),
            }),
            ("ignore", [friend]) => Some(Self::Ignore {
                friend: friend.clone(),
            }),
            _ => None,
        }
    }

    pub fn obey(&self, device: &Device<SignalSessions>) -> String {
        match self {
            Self::List => list(device),
            Self::Introduce { contacts, words } => introduce(device, contacts, words),
            Self::Meet { friend, name, ours } => {
                let names = Names { theirs: name, ours };
                first_of(device, friend, |which| {
                    let met = device.act(|client, moment| client.meet(which, names, moment));
                    said(met, format!("agreed to meet {name}"))
                })
            }
            Self::Ignore { friend } => first_of(device, friend, |(with, number)| {
                device.act(|client, _| client.ignore(with, number));
                "ignored. Nobody was told".to_owned()
            }),
        }
    }
}

fn introduce(
    device: &Device<SignalSessions>,
    [first, second]: &[String; 2],
    [of_first, of_second]: &[String; 2],
) -> String {
    with_contact(device, first, |one| {
        with_contact(device, second, |other| {
            let pair = [(one, of_first.as_str()), (other, of_second.as_str())];
            let asked = device.act(|client, moment| client.introduce(pair, moment));
            said(asked, format!("asked {first}, and {second} after that"))
        })
    })
}

/// Finds the oldest suggestion of a contact.
fn first_of(
    device: &Device<SignalSessions>,
    friend: &str,
    action: impl Fn((Identity, [u8; 16])) -> String,
) -> String {
    with_contact(device, friend, |with| {
        let number = device.act(|client, _| {
            let suggestions = &client.contacts().get(&with)?.suggestions;
            suggestions.first().map(|suggestion| suggestion.number)
        });
        number.map_or_else(
            || format!("error {friend} suggests nobody"),
            |number| action((with, number)),
        )
    })
}

fn list(device: &Device<SignalSessions>) -> String {
    let of_one = |contact: &Contact| {
        let suggestions = contact.suggestions.iter();
        let line = |suggestion: &alkanet_messaging_core::Suggestion| {
            format!("{}: {}", contact.name, suggestion.name)
        };
        suggestions.map(line).collect::<Vec<_>>()
    };
    let all = device.act(|client, _| {
        let contacts = client.contacts().values();
        contacts.flat_map(of_one).collect::<Vec<_>>()
    });
    format!("suggestions {}", all.join(", "))
}

#[cfg(test)]
mod tests {
    use super::Introducing;

    #[test]
    fn our_own_name_can_have_spaces_or_be_missing() {
        for ours in ["", "Ana K."] {
            let meet = Introducing::Meet {
                friend: "Eve".to_owned(),
                name: "Ben".to_owned(),
                ours: ours.to_owned(),
            };
            let line = format!("Eve Ben {ours}");
            assert_eq!(Introducing::parse("meet", &line), Some(meet));
        }
        let four = Introducing::parse("introduce", "Ana Ben gardener singer");
        assert!(matches!(four, Some(Introducing::Introduce { .. })));
        assert_eq!(Introducing::parse("suggestions", "Eve"), None);
    }
}
