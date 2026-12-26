// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What a person can type.

use alkanet_routes_core::Mode;

pub const HELP: &str = "\
commands:
  invite                    create an invite for one person
  accept <name> <invite>    use an invite, and call its author <name>
  send <name> <text>        write a message
  mode <name> private|fast  use Tor, or connect directly and show your IP address
  safety <name>             show the safety number, to compare in person
  delete <name>             delete a contact and the chat for good
  quit";

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Invite,
    Accept { name: String, invite: String },
    Send { name: String, text: String },
    Mode { name: String, mode: Mode },
    Safety { name: String },
    Delete { name: String },
    Quit,
}

impl Command {
    pub fn parse(line: &str) -> Option<Self> {
        let (word, rest) = split(line);
        let (name, other) = split(rest);
        let name = name.to_owned();
        match word {
            "invite" if rest.is_empty() => Some(Self::Invite),
            "quit" if rest.is_empty() => Some(Self::Quit),
            "accept" if !other.is_empty() => Some(Self::Accept {
                name,
                invite: other.to_owned(),
            }),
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
            "safety" if !name.is_empty() && other.is_empty() => Some(Self::Safety { name }),
            "delete" if !name.is_empty() && other.is_empty() => Some(Self::Delete { name }),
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
        let (name, text) = ("Ana".to_owned(), "hi  there".to_owned());
        assert_eq!(Command::parse(" invite "), Some(Command::Invite));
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
        let send = Command::Send {
            name: name.clone(),
            text,
        };
        assert_eq!(Command::parse("send Ana hi  there"), Some(send));
        let accept = Command::Accept {
            name,
            invite: "alkanet:abc".to_owned(),
        };
        assert_eq!(Command::parse("accept Ana alkanet:abc"), Some(accept));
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
            "invite Ana",
            "hello",
        ] {
            assert_eq!(Command::parse(line), None, "{line}");
        }
    }
}
