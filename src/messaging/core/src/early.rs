// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What one of our devices said about a message that is not here yet: a reaction, a change, or taking it back. It
//! waits until the message arrives, as what was read elsewhere does (`syncing.rs`). See ADR-0043.

use crate::client::Client;
use crate::contact::{Contact, Message};
use crate::own_copies::is_newer;
use crate::reactions::is_sign;
use crate::records::Part;
use alkanet_crypto_core::{Identity, Sessions};
use alkanet_envelope_core::{About, EventId, FormatError, Reader, Writer};
use alloc::string::String;
use alloc::vec::Vec;

/// How many notes a chat keeps for messages that did not arrive yet.
pub const MAX_EARLY_NOTES: usize = 100;
/// How long they are kept.
pub const EARLY_NOTES_FOR: u64 = 30 * 24 * 3_600_000;

/// A note that waits for its message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EarlyNote {
    of: EventId,
    event: EventId,
    at: u64,
    what: About,
    /// When it arrived here, by our clock.
    heard: u64,
}

impl Message {
    /// Whether the author may give it this text.
    fn takes_change(&self, text: &str, at: u64) -> bool {
        let is_text = !self.is_forwarded() && self.attachment.is_none() && !text.is_empty();
        // A late one does not undo a newer one.
        self.is_ours() && is_text && at >= self.notes.changed_at
    }
}

impl Contact {
    /// The end of what our own devices share about this chat: when our timer was set, and the notes that wait.
    /// Nothing if there is neither, as before they were kept.
    pub(crate) fn write_early(&self, writer: Writer) -> Writer {
        let wishes = self.wishes;
        if wishes.ours_at == 0 && self.shared.early_notes.is_empty() {
            return writer;
        }
        let writer = writer.number(wishes.ours_at).fixed(&wishes.ours_event);
        let notes = &self.shared.early_notes;
        let writer = writer.number(notes.len() as u64);
        notes.iter().fold(writer, |writer, note| {
            let (kind, text) = match &note.what {
                About::TakenBack => (0, ""),
                About::Reaction(text) => (1, text.as_str()),
                About::Change(text) => (2, text.as_str()),
                About::Reply(text) => (3, text.as_str()),
            };
            let writer = writer.fixed(&note.of.0).fixed(&note.event.0);
            let writer = writer.number(note.at).number(note.heard).byte(kind);
            writer.sized(text.as_bytes())
        })
    }

    /// Reads what [`Contact::write_early`] wrote. Contacts saved before have nothing: 0, and no notes.
    pub(crate) fn read_early(&mut self, value: &mut Reader<'_>) -> Result<(), FormatError> {
        if value.is_empty() {
            return Ok(());
        }
        self.wishes.ours_at = value.number()?;
        self.wishes.ours_event = value.fixed()?;
        let count = value.number()?;
        if count > MAX_EARLY_NOTES as u64 {
            return Err(FormatError::TooLarge);
        }
        for _ in 0..count {
            let (of, event) = (EventId(value.fixed()?), EventId(value.fixed()?));
            let (at, heard) = (value.number()?, value.number()?);
            let kind = value.byte()?;
            let text: String = value.text()?;
            let what = match kind {
                0 => About::TakenBack,
                1 => About::Reaction(text),
                2 => About::Change(text),
                3 => About::Reply(text),
                _ => return Err(FormatError::Invalid),
            };
            let note = EarlyNote {
                of,
                event,
                at,
                what,
                heard,
            };
            self.shared.early_notes.push(note);
        }
        Ok(())
    }
}

impl<S: Sessions> Client<S> {
    /// What another own device said about a message. If it is not here yet, it waits for it.
    pub(crate) fn own_note(
        &mut self,
        chat: Identity,
        of: EventId,
        ((event, at), what): ((EventId, u64), About),
        now: u64,
    ) {
        let Some(contact) = self.contacts.get_mut(&chat) else {
            return;
        };
        if let Some(position) = contact.messages.iter().position(|message| message.id == of) {
            return self.apply_note(chat, position, (event, at), what);
        }
        let early = &mut contact.shared.early_notes;
        early.retain(|note| note.heard.saturating_add(EARLY_NOTES_FOR) > now);
        if early.len() < MAX_EARLY_NOTES {
            let note = EarlyNote {
                of,
                event,
                at,
                what,
                heard: now,
            };
            early.push(note);
        }
        self.unsaved.mark(Part::Contact(chat));
    }

    /// A message arrived. What our devices said about it before applies now.
    pub(crate) fn noted_early(&mut self, chat: Identity, of: EventId) {
        let Some(contact) = self.contacts.get_mut(&chat) else {
            return;
        };
        if contact.shared.early_notes.iter().all(|note| note.of != of) {
            return;
        }
        let Some(position) = contact.messages.iter().position(|message| message.id == of) else {
            return;
        };
        let notes = core::mem::take(&mut contact.shared.early_notes);
        let (waiting, rest): (Vec<EarlyNote>, _) =
            notes.into_iter().partition(|note| note.of == of);
        contact.shared.early_notes = rest;
        self.unsaved.mark(Part::Contact(chat));
        for note in waiting {
            self.apply_note(chat, position, (note.event, note.at), note.what);
        }
    }

    /// Our own devices react to any message, but change and take back only ours. What the contact said stays.
    fn apply_note(
        &mut self,
        chat: Identity,
        position: usize,
        (event, at): (EventId, u64),
        what: About,
    ) {
        let contact = self.contacts.get_mut(&chat);
        let message = contact.and_then(|contact| contact.messages.get_mut(position));
        let Some(message) = message.filter(|message| !message.notes.is_gone) else {
            return;
        };
        match what {
            About::Reaction(sign) if is_sign(&sign) => {
                let notes = &mut message.notes;
                if !is_newer((at, event), (notes.ours_at, notes.ours_event)) {
                    return;
                }
                (notes.ours, notes.ours_at, notes.ours_event) = (sign, at, event.0);
            }
            About::Change(text) if message.takes_change(&text, at) => {
                (message.text, message.notes.changed_at) = (text, at.max(1));
            }
            About::TakenBack if message.is_ours() => {
                let of = message.id;
                self.erase(chat, of);
                return;
            }
            _ => return,
        }
        let position = position as u64;
        self.unsaved.mark(Part::Message(chat, position));
        self.unsaved.mark(Part::Notes(chat, position));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::copies::UNKNOWN;
    use crate::noted::Notes;
    use crate::who::Who;
    use alkanet_routes_core::Mode;

    fn contact() -> Contact {
        Contact::new(String::new(), Mode::Fast, UNKNOWN, Who::Earlier)
    }

    fn read_back(contact: &Contact) -> Contact {
        let bytes = contact.write_early(Writer::new()).finish();
        let mut read = self::contact();
        read.read_early(&mut Reader::new(&bytes))
            .expect("it is valid");
        read
    }

    #[test]
    fn what_main_saved_reads_with_no_times_and_no_waiting_notes() {
        let reacted = Notes {
            ours: String::from("👍"),
            ..Notes::default()
        };
        assert_eq!(
            Notes::read(&mut Reader::new(&reacted.write().finish()[1..])),
            Ok(reacted)
        );
        assert!(
            contact().write_early(Writer::new()).finish().is_empty(),
            "as main saved it"
        );
        assert_eq!(read_back(&contact()).shared.early_notes, Vec::new());
    }

    #[test]
    fn times_and_waiting_notes_survive_a_restart() {
        let notes = Notes {
            ours: String::from("👍"),
            ours_at: 7,
            ours_event: [3; 16],
            ends_at: 9,
            answers: Some(EventId([4; 16])),
            ..Notes::default()
        };
        assert_eq!(
            Notes::read(&mut Reader::new(&notes.write().finish()[1..])),
            Ok(notes)
        );
        let mut contact = contact();
        (contact.wishes.ours_at, contact.wishes.ours_event) = (5, [6; 16]);
        for what in [
            About::TakenBack,
            About::Reaction("❤️".into()),
            About::Change("new".into()),
        ] {
            let note = EarlyNote {
                of: EventId([1; 16]),
                event: EventId([2; 16]),
                at: 3,
                what,
                heard: 4,
            };
            contact.shared.early_notes.push(note);
        }
        let read = read_back(&contact);
        assert_eq!(read.shared.early_notes, contact.shared.early_notes);
        assert_eq!((read.wishes.ours_at, read.wishes.ours_event), (5, [6; 16]));
    }
}
