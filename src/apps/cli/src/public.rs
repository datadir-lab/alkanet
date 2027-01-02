// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Commands about public addresses, ours and those of others. See ADR-0038.

use crate::command::split;
use crate::obey::said;
use alkanet_crypto_core::Identity;
use alkanet_crypto_signal::SignalSessions;
use alkanet_identity_core::PublicAddress;
use alkanet_messaging_core::{
    Client, CommandError, Names, OpenAddress, Searched, Standing, Trouble,
};
use alkanet_messaging_driver::Device;

pub const HELP: &str = "  public on|new|off|show    open a public address, replace it, give it up, or show it. It needs an
                            account of its own, so start another client for it
  welcome <code> <name>     accept someone who asked at your public address, and call them <name>
  decline <code>            decline them, and tell nobody
  ask <name> <address> [your name]
                            ask at a public address, and call its owner <name>
  searches                  list whom you look for
  stop <name>               stop looking for someone";

#[derive(Debug, PartialEq, Eq)]
pub enum Public {
    Open,
    Close,
    Show,
    Welcome {
        code: String,
        name: String,
    },
    Decline {
        code: String,
    },
    Ask {
        name: String,
        address: String,
        ours: String,
    },
    Searches,
    Stop {
        name: String,
    },
}

impl Public {
    pub fn parse(word: &str, rest: &str) -> Option<Self> {
        let (first, other) = split(rest);
        let [name, code] = [first, first].map(str::to_owned);
        match (word, first, other) {
            ("public", "on" | "new", "") => Some(Self::Open),
            ("public", "off", "") => Some(Self::Close),
            ("public", "show", "") => Some(Self::Show),
            ("searches", "", "") => Some(Self::Searches),
            (_, "", _) => None,
            ("decline", _, "") => Some(Self::Decline { code }),
            ("stop", _, "") => Some(Self::Stop { name }),
            (_, _, "") => None,
            ("welcome", _, name) if !name.contains(' ') => {
                let name = name.to_owned();
                Some(Self::Welcome { code, name })
            }
            ("ask", _, _) => {
                let (address, ours) = split(other);
                let (address, ours) = (address.to_owned(), ours.to_owned());
                Some(Self::Ask {
                    name,
                    address,
                    ours,
                })
            }
            _ => None,
        }
    }

    pub fn obey(&self, device: &Device<SignalSessions>) -> String {
        match self {
            Self::Open => {
                let opened = device.act(Client::open_address);
                match opened {
                    Ok(public) => format!("public address {}", public.to_text()),
                    Err(error) => not_opened(error),
                }
            }
            Self::Close => {
                device.act(|client, _| client.close_address());
                "public address is given up. Everyone whom you accepted stays a contact".to_owned()
            }
            Self::Show => show(device),
            Self::Welcome { code, name } => with_request(device, code, |identity| {
                let allowed = device.act(|client, moment| {
                    client.name_contact(identity, name)?;
                    client.allow(identity, moment)
                });
                said(allowed, format!("allowed {name}"))
            }),
            Self::Decline { code } => with_request(device, code, |identity| {
                let declined = device.act(|client, _| client.forget(identity));
                said(declined, format!("declined {code}"))
            }),
            Self::Ask {
                name,
                address,
                ours,
            } => ask(device, address, Names { theirs: name, ours }),
            Self::Searches => {
                let searches = device.act(|client, _| client.searches());
                let searches: Vec<_> = searches.iter().map(describe).collect();
                format!("looking for: {}", searches.join(", "))
            }
            Self::Stop { name } => {
                let stopped = device.act(|client, _| {
                    let searches = client.searches();
                    let search = searches.iter().find(|search| search.name == *name);
                    let search = search.ok_or(CommandError::UnknownContact)?;
                    client.stop_search(search.address);
                    Ok(())
                });
                said(stopped, format!("stopped {name}"))
            }
        }
    }
}

fn show(device: &Device<SignalSessions>) -> String {
    let Some(open) = device.act(|client, _| client.public_address()) else {
        return "you have no public address".to_owned();
    };
    format!(
        "public address ({}) {}",
        state(&open),
        open.public.to_text()
    )
}

fn state(open: &OpenAddress) -> &'static str {
    match open {
        _ if open.too_large => {
            "your account has changed too often to fit on a public address. Share an invite instead"
        }
        _ if open.shown => "people find you",
        _ if open.refused => "your relay is too old for public addresses",
        _ => "not at your relay yet",
    }
}

fn ask(device: &Device<SignalSessions>, address: &str, names: Names<'_>) -> String {
    let Ok(public) = PublicAddress::from_text(address) else {
        return "error this is not a public address".to_owned();
    };
    let done = format!("looking for {}", names.theirs);
    said(device.act(|client, _| client.search(&public, names)), done)
}

fn describe(search: &Searched) -> String {
    let trouble = match search.trouble {
        None => return search.name.clone(),
        Some(Trouble::Missing) => "nobody is at this address at the moment",
        Some(Trouble::False) => "the relay shows someone else, so nothing was sent",
        Some(Trouble::Outdated) => "they have not been there for two weeks",
        Some(Trouble::Unreachable) => "their relay has no onion address",
    };
    format!("{} ({trouble})", search.name)
}

/// Tells requests apart, because we have no names for them.
pub fn code(identity: Identity) -> String {
    let [_, a, b, c, d, ..] = identity.0;
    format!("{:08x}", u32::from_be_bytes([a, b, c, d]))
}

fn with_request(
    device: &Device<SignalSessions>,
    wanted: &str,
    action: impl FnOnce(Identity) -> String,
) -> String {
    let found = device.act(|client, _| {
        let mut contacts = client.contacts().iter();
        let is_wanted = |(identity, contact): &(&Identity, &alkanet_messaging_core::Contact)| {
            contact.standing(**identity) == Standing::Requested && code(**identity) == wanted
        };
        contacts.find(is_wanted).map(|(identity, _)| *identity)
    });
    found.map_or_else(|| format!("error there is no request {wanted}"), action)
}

/// Why a public address could not be opened.
fn not_opened(error: CommandError) -> String {
    match error {
        CommandError::NotSeparate => {
            "error this account has private chats. Start a client in another folder \
                                      for a public address"
                .to_owned()
        }
        CommandError::TooManyChanges => {
            "error your account has changed too often to fit on a public \
                                         address. Share an invite instead"
                .to_owned()
        }
        error => format!("error {error:?}"),
    }
}

#[cfg(test)]
mod tests {
    use super::{Public, state};
    use alkanet_crypto_core::PublicKey;
    use alkanet_envelope_core::Address;
    use alkanet_identity_core::PublicAddress;
    use alkanet_messaging_core::OpenAddress;

    #[test]
    fn names_an_address_too_large_for_a_relay() {
        let public = PublicAddress {
            relay: "relay.example:4600".to_owned(),
            address: Address([1; 32]),
            account: PublicKey(vec![2; 8]),
        };
        let open = OpenAddress {
            public,
            shown: false,
            refused: false,
            too_large: true,
        };
        let said = "your account has changed too often to fit on a public address. Share an invite instead";
        assert_eq!(state(&open), said);
        let fits = OpenAddress {
            too_large: false,
            ..open
        };
        assert_eq!(state(&fits), "not at your relay yet");
    }

    #[test]
    fn understands_every_command() {
        let text = str::to_owned;
        for (word, rest, expected) in [
            ("public", "on", Public::Open),
            ("public", "new", Public::Open),
            ("public", "off", Public::Close),
            ("public", "show", Public::Show),
            ("searches", "", Public::Searches),
            ("decline", "0a0b", Public::Decline { code: text("0a0b") }),
            ("stop", "Ana", Public::Stop { name: text("Ana") }),
        ] {
            assert_eq!(Public::parse(word, rest), Some(expected), "{word} {rest}");
        }
        let (code, name) = (text("0a0b"), text("Ben"));
        let welcome = Public::Welcome { code, name };
        assert_eq!(Public::parse("welcome", "0a0b Ben"), Some(welcome));
        let ask = Public::Ask {
            name: text("Ana"),
            address: text("alkanet-public:abc"),
            ours: text("Ben B."),
        };
        let line = "Ana alkanet-public:abc Ben B.";
        assert_eq!(Public::parse("ask", line), Some(ask));
        for (word, rest) in [
            ("public", ""),
            ("public", "maybe"),
            ("welcome", "0a0b"),
            ("welcome", "0a0b Ben B."),
            ("decline", ""),
            ("ask", "Ana"),
            ("stop", ""),
        ] {
            assert_eq!(Public::parse(word, rest), None, "{word} {rest}");
        }
    }
}
