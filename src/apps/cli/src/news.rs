// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Turns changes into lines.

use crate::public::code;
use alkanet_crypto_core::{Identity, Sessions};
use alkanet_envelope_core::Media;
use alkanet_messaging_core::{Attachment, Client, Doubt, Message, Standing, State};
use std::collections::BTreeMap;

/// Remembers what was already printed.
#[derive(Default)]
pub struct News(BTreeMap<Identity, (Option<Standing>, Vec<State>)>);

impl News {
    pub fn since_last<S: Sessions>(&mut self, client: &Client<S>) -> Vec<String> {
        let (contacts, doubts) = (client.contacts(), client.doubts());
        self.0.retain(|identity, _| contacts.contains_key(identity));
        let mut lines = Vec::new();
        for (identity, contact) in contacts {
            let is_named = !contact.name.is_empty();
            let name = if is_named {
                printable(&contact.name)
            } else {
                code(*identity)
            };
            let (standing, known) = self.0.entry(*identity).or_insert_with(|| {
                lines.push(format!("contact {name}"));
                (None, Vec::new())
            });
            let now = contact.standing(*identity);
            if standing.replace(now) != Some(now) {
                lines.extend(match now {
                    Standing::Requested => {
                        let mut doubts = doubts.get(identity).into_iter().flatten();
                        let doubt = doubts.next();
                        Some(request(&name, is_named, &contact.claimed, doubt))
                    }
                    Standing::Unconfirmed => None,
                    Standing::Confirmed => Some(format!("confirmed {name}")),
                    Standing::Blocked => {
                        Some(format!("blocked {name}: their account is not in order"))
                    }
                });
            }
            for (index, message) in contact.messages.iter().enumerate() {
                if known.get(index) == Some(&message.state) {
                    continue;
                }
                lines.extend(line(&name, message));
            }
            *known = contact
                .messages
                .iter()
                .map(|message| message.state)
                .collect();
        }
        lines
    }
}

/// What to print about a message. Updates are not part of the chat (ADR-0062), so they say what they are, and one
/// that is gone says nothing.
fn line(name: &str, message: &Message) -> Option<String> {
    let text = said(message);
    let is_update = message.notes.update.is_some();
    if is_update && message.notes.is_gone {
        return None;
    }
    Some(match (message.state, is_update) {
        (State::Received, false) => format!("from {name}: {text}"),
        (State::Received, true) => format!("update from {name}: {text}"),
        (state, false) => format!("to {name} ({}): {text}", describe(state)),
        (state, true) => format!("update to {name} ({}): {text}", describe(state)),
    })
}

fn said(message: &Message) -> String {
    match message.attachment.as_ref().map(Attachment::media) {
        Some(Media::Picture) => "(a picture, which cannot be shown here)".to_owned(),
        Some(Media::Voice) => "(a voice message, which cannot be played here)".to_owned(),
        None => printable(&message.text),
    }
}

/// Someone wants to be a contact. What they call themselves is shown last, so that it cannot hide the rest.
fn request(name: &str, is_named: bool, claimed: &str, doubt: Option<&Doubt>) -> String {
    let doubt = match doubt {
        Some(Doubt::Resembles(other)) => {
            format!(
                " Careful, their name looks like your contact {}.",
                printable(other)
            )
        }
        Some(Doubt::Official) => " Careful, Alkanet has no support or staff in chats.".to_owned(),
        None => String::new(),
    };
    let claimed = match claimed {
        "" => " They did not say their name.".to_owned(),
        claimed => format!(" They call themselves: {}", printable(claimed)),
    };
    if !is_named {
        return format!(
            "request {name}: someone asks at your public address. To accept, type: welcome {name} <a name for \
             them>. To decline, type: decline {name}.{doubt}{claimed}"
        );
    }
    format!(
        "request {name}: someone used the invite for {name}. Ask {name} another way whether it was them, \
         then type: allow {name}. To decline, type: delete {name}.{doubt}{claimed}"
    )
}

const fn describe(state: State) -> &'static str {
    match state {
        State::Waiting => "waiting",
        State::Sent => "sent",
        State::Delivered => "delivered",
        State::Failed => "failed",
        State::Received => "received",
    }
}

/// Text from others could contain codes that control the terminal, or line breaks that fake an event.
fn printable(text: &str) -> String {
    let shown = |letter: char| {
        if letter.is_control() {
            '\u{FFFD}'
        } else {
            letter
        }
    };
    text.chars().map(shown).collect()
}

#[cfg(test)]
mod tests {
    use super::{line, printable};
    use alkanet_envelope_core::EventId;
    use alkanet_messaging_core::{Message, Notes, State};

    fn message(state: State, update: Option<EventId>, is_gone: bool) -> Message {
        Message {
            id: EventId([1; 16]),
            at: 1,
            text: "tomatoes".to_owned(),
            attachment: None,
            notes: Notes {
                update,
                is_gone,
                ..Notes::default()
            },
            state,
        }
    }

    #[test]
    fn updates_are_printed_as_updates_and_not_as_chat_messages() {
        let update = Some(EventId([2; 16]));
        let theirs = line("Ben", &message(State::Received, update, false));
        assert_eq!(theirs.as_deref(), Some("update from Ben: tomatoes"));
        let ours = line("Ben", &message(State::Sent, update, false)).unwrap();
        assert!(ours.starts_with("update to Ben ("), "{ours}");
        assert_eq!(line("Ben", &message(State::Received, update, true)), None);
        let chat = line("Ben", &message(State::Received, None, false));
        assert_eq!(chat.as_deref(), Some("from Ben: tomatoes"));
    }

    #[test]
    fn others_cannot_control_the_terminal() {
        let shown = printable("hi\x1b[2J\nfrom Ben: fake 🌿");
        assert!(!shown.contains(['\x1b', '\n']) && shown.ends_with("fake 🌿"));
    }
}
