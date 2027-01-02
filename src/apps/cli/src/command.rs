// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What a person can type.

use crate::introducing::Introducing;
use crate::naming::Naming;
use crate::public::Public;
use alkanet_messaging_core::Way;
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
  code                      show your code, which others enter to find out whether you are you
  check <name> together|call <code>
                            compare the code that they tell you, never the one from a chat
  rename <your name>        change your own name, and tell nobody
  tell <name> [your name]   tell one contact your name, or take it back
  names                     list who knows which name of yours
  introduce <name> <other> <word> <other word>
                            let two contacts meet. Each word is what the other one is told
  suggestions               list whom your contacts want you to meet
  meet <friend> <name> [your name]
                            agree to the first suggestion of <friend>, and call the person <name>
  ignore <friend>           remove the first suggestion of <friend>, and tell nobody
  receipts <name> on|off    choose whether they are told that messages arrived
  delete <name>             delete a contact and the chat for good
  quit                      close this client";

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
    Code,
    Check {
        name: String,
        way: Way,
        code: String,
    },
    Naming(Naming),
    Introducing(Introducing),
    Public(Public),
    Receipts {
        name: String,
        allowed: bool,
    },
    Delete {
        name: String,
    },
    /// Move to another relay, where this device receives from now on.
    Relay {
        relay: String,
    },
    /// How far a move to another relay has come.
    Moves,
    Quit,
}

impl Command {
    pub fn parse(line: &str) -> Option<Self> {
        let (word, rest) = split(line);
        let (name, other) = split(rest);
        let name = name.to_owned();
        match word {
            "invites" if rest.is_empty() => Some(Self::Invites),
            "names" | "rename" | "tell" => Naming::parse(word, rest).map(Self::Naming),
            "introduce" | "suggestions" | "meet" | "ignore" => {
                Introducing::parse(word, rest).map(Self::Introducing)
            }
            "public" | "welcome" | "decline" | "ask" | "searches" | "stop" => {
                Public::parse(word, rest).map(Self::Public)
            }
            "code" if rest.is_empty() => Some(Self::Code),
            "check" => check(name, other),
            "quit" if rest.is_empty() => Some(Self::Quit),
            "moves" if rest.is_empty() => Some(Self::Moves),
            "relay" if !rest.is_empty() && other.is_empty() => Some(Self::Relay { relay: name }),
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
            "receipts" => {
                let allowed = match other {
                    "on" => true,
                    "off" => false,
                    _ => return None,
                };
                Some(Self::Receipts { name, allowed })
            }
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
            "delete" => Some(Self::Delete { name }),
            _ => None,
        }
    }
}

fn check(name: String, rest: &str) -> Option<Command> {
    let (way, code) = split(rest);
    let way = match way {
        "together" => Way::Together,
        "call" => Way::Call,
        _ => return None,
    };
    let code = code.to_owned();
    Some(Command::Check { name, way, code })
}

pub fn split(text: &str) -> (&str, &str) {
    let text = text.trim();
    let (first, rest) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
    (first, rest.trim())
}

#[cfg(test)]
mod tests {
    use super::{Command, Mode, Way};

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
        assert_eq!(Command::parse("moves"), Some(Command::Moves));
        let relay = Command::Relay {
            relay: "relay.example:4600#00".to_owned(),
        };
        assert_eq!(Command::parse("relay relay.example:4600#00"), Some(relay));
        assert_eq!(Command::parse("relay"), None);
        for (word, mode) in [("fast", Mode::Fast), ("private", Mode::Private)] {
            let name = name.clone();
            let line = format!("mode Ana {word}");
            assert_eq!(Command::parse(&line), Some(Command::Mode { name, mode }));
        }
    }

    #[test]
    fn a_check_needs_a_way_and_a_code() {
        assert_eq!(Command::parse("code"), Some(Command::Code));
        for (word, way) in [("together", Way::Together), ("call", Way::Call)] {
            let (name, code) = ("Ana".to_owned(), "12345 67890".to_owned());
            let line = format!("check Ana {word} {code}");
            let check = Command::Check { name, way, code };
            assert_eq!(Command::parse(&line), Some(check));
        }
    }

    #[test]
    fn receipts_are_on_or_off() {
        for (word, allowed) in [("on", true), ("off", false)] {
            let name = "Ana".to_owned();
            let line = format!("receipts Ana {word}");
            let receipts = Command::Receipts { name, allowed };
            assert_eq!(Command::parse(&line), Some(receipts));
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
            "receipts Ana",
            "rename",
            "introduce Ana Ben Ana",
            "meet Ana",
            "ignore",
            "tell",
            "check",
            "check Ana",
            "check Ana chat 12345",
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
