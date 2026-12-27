// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What a person can type.

use alkanet_routes_core::Mode;

pub const HELP: &str = "\
commands:
  invite <name>             create an invite for one person, whom you call <name>
  invites                   list the invites that nobody has used yet
  withdraw <name>           make an unused invite useless
  allow <name>              accept someone who used your invite. To decline, delete them
  accept <name> <invite> [your name]
                            use an invite, and call its author <name>. They see your name only
                            if you add it
  send <name> <text>        write a message
  mode <name> private|fast  use Tor, or connect directly and show your IP address
  safety <name>             show the safety number, to compare in person, never in the chat itself
  delete <name>             delete a contact and the chat for good
  quit";

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Invite {
        name: String,
    },
    Invites,
    Withdraw {
        name: String,
    },
    Allow {
        name: String,
    },
    Accept {
        name: String,
        invite: String,
        ours: String,
    },
    Send {
        name: String,
        text: String,
    },
    Mode {
        name: String,
        mode: Mode,
    },
    Safety {
        name: String,
    },
    Delete {
        name: String,
    },
    Quit,
}

impl Command {
    pub fn parse(line: &str) -> Option<Self> {
        let (word, rest) = split(line);
        let (name, other) = split(rest);
        let name = name.to_owned();
        match word {
            "invites" if rest.is_empty() => Some(Self::Invites),
            "quit" if rest.is_empty() => Some(Self::Quit),
            "accept" if !other.is_empty() => {
                let (invite, ours) = split(other);
                Some(Self::Accept {
                    name,
                    invite: invite.to_owned(),
                    ours: ours.to_owned(),
                })
            }
            "send" if !other.is_empty() => Some(Self::Send {
                name,
                text: other.to_owned(),
            }),
            "mode" => {
                let mode = match other {
                    "private" => Mode::Private,
                    "fast" => Mode::Fast,
                    _ => return None,
                };
                Some(Self::Mode { name, mode })
            }
            _ if name.is_empty() || !other.is_empty() => None,
            "invite" => Some(Self::Invite { name }),
            "withdraw" => Some(Self::Withdraw { name }),
            "allow" => Some(Self::Allow { name }),
            "safety" => Some(Self::Safety { name }),
            "delete" => Some(Self::Delete { name }),
            _ => None,
        }
    }
}

fn split(text: &str) -> (&str, &str) {
    let text = text.trim();
    let (first, rest) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
    (first, rest.trim())
}

#[cfg(test)]
mod tests {
    use super::{Command, Mode};

    #[test]
    fn understands_every_command() {
        let name = "Ana".to_owned();
        let invite = Command::Invite { name: name.clone() };
        assert_eq!(Command::parse(" invite Ana "), Some(invite));
        assert_eq!(Command::parse("invites"), Some(Command::Invites));
        let allow = Command::Allow { name: name.clone() };
        assert_eq!(Command::parse("allow Ana"), Some(allow));
        let withdraw = Command::Withdraw { name: name.clone() };
        assert_eq!(Command::parse("withdraw Ana"), Some(withdraw));
        assert_eq!(Command::parse("quit"), Some(Command::Quit));
        assert_eq!(
            Command::parse("safety Ana"),
            Some(Command::Safety { name: name.clone() })
        );
        for (word, mode) in [("fast", Mode::Fast), ("private", Mode::Private)] {
            let name = name.clone();
            let line = format!("mode Ana {word}");
            assert_eq!(Command::parse(&line), Some(Command::Mode { name, mode }));
        }
    }

    #[test]
    fn the_rest_of_a_line_can_have_spaces() {
        let (name, text) = ("Ana".to_owned(), "hi  there".to_owned());
        let send = Command::Send {
            name: name.clone(),
            text,
        };
        assert_eq!(Command::parse("send Ana hi  there"), Some(send));
        for ours in ["", "Ben B."] {
            let accept = Command::Accept {
                name: name.clone(),
                invite: "alkanet:abc".to_owned(),
                ours: ours.to_owned(),
            };
            let line = format!("accept Ana alkanet:abc {ours}");
            assert_eq!(Command::parse(&line), Some(accept));
        }
    }

    #[test]
    fn asks_again_when_something_is_missing() {
        for line in [
            "",
            "send",
            "send Ana",
            "accept Ana",
            "safety",
            "mode Ana",
            "mode Ana secret",
            "mode private",
            "invite",
            "invite Ana Ben",
            "allow",
            "hello",
        ] {
            assert_eq!(Command::parse(line), None, "{line}");
        }
    }
}
