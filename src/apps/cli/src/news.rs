// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Turns changes into lines.

use alkanet_crypto_core::Identity;
use alkanet_messaging_core::{Contact, Standing, State};
use std::collections::BTreeMap;

/// Remembers what was already printed.
#[derive(Default)]
pub struct News(BTreeMap<Identity, (Option<Standing>, Vec<State>)>);

impl News {
    pub fn since_last(&mut self, contacts: &BTreeMap<Identity, Contact>) -> Vec<String> {
        self.0.retain(|identity, _| contacts.contains_key(identity));
        let mut lines = Vec::new();
        for (identity, contact) in contacts {
            let name = printable(&contact.name);
            let (standing, known) = self.0.entry(*identity).or_insert_with(|| {
                lines.push(format!("contact {name}"));
                (None, Vec::new())
            });
            let now = contact.standing(*identity);
            if standing.replace(now) != Some(now) {
                lines.extend(match now {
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
                let text = printable(&message.text);
                lines.push(match message.state {
                    State::Received => format!("from {name}: {text}"),
                    state => format!("to {name} ({}): {text}", describe(state)),
                });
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
    use super::printable;

    #[test]
    fn others_cannot_control_the_terminal() {
        let shown = printable("hi\x1b[2J\nfrom Ben: fake 🌿");
        assert!(!shown.contains(['\x1b', '\n']) && shown.ends_with("fake 🌿"));
    }
}
