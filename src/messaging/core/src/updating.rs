// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Updates that arrive, and what is shown of all updates. See ADR-0066.

use crate::attachments::Attachment;
use crate::client::Client;
use crate::contact::{Contact, Message, State};
use crate::records::Part;
use crate::updates::UPDATE_LIFE;
use crate::who::Standing;
use alkanet_crypto_core::{Identity, Sessions};
use alkanet_envelope_core::EventId;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

/// One update as it is shown. Nothing says who looked at it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Update {
    /// Ours: what [`Client::take_back_update`] knows. Theirs: their copy.
    pub id: EventId,
    /// Who wrote it, or `None` if we did.
    pub from: Option<Identity>,
    /// When it was written, by the author's clock.
    pub at: u64,
    /// When it disappears, by our clock.
    pub ends_at: u64,
    /// Empty if it is a picture.
    pub text: String,
    pub attachment: Option<Attachment>,
    /// The chat and the message there that holds the picture, for [`Client::reading`].
    pub place: (Identity, EventId),
    /// Of ours: how many of the chosen contacts got it. Of theirs: 0.
    pub delivered: usize,
    /// Of ours: how many contacts were chosen. Of theirs: 0.
    pub sent_to: usize,
}

impl Update {
    fn of(with: Identity, message: &Message) -> Self {
        let is_ours = message.state != State::Received;
        Self {
            id: message.notes.update.unwrap_or(message.id),
            from: (!is_ours).then_some(with),
            at: message.at,
            ends_at: message.notes.ends_at,
            text: message.text.clone(),
            attachment: message.attachment.clone(),
            place: (with, message.id),
            delivered: 0,
            sent_to: 0,
        }
    }
}

impl Contact {
    /// Its updates that are still there.
    fn updates(&self, now: u64) -> impl Iterator<Item = &Message> {
        let messages = self
            .messages
            .iter()
            .filter(|message| message.notes.update.is_some());
        messages.filter(move |message| !message.notes.is_gone && !message.has_ended(now))
    }
}

impl<S: Sessions> Client<S> {
    /// The updates to show, newest first. Ours count as one each, however many copies there are.
    #[must_use]
    pub fn updates(&self, now: u64) -> Vec<Update> {
        let mut ours: BTreeMap<EventId, Update> = BTreeMap::new();
        let mut theirs = Vec::new();
        for (with, contact) in &self.contacts {
            for message in contact.updates(now) {
                if message.state == State::Received {
                    if !contact.updates.hidden {
                        theirs.push(Update::of(*with, message));
                    }
                    continue;
                }
                let update = ours.entry(message.notes.update.unwrap_or(message.id));
                let update = update.or_insert_with(|| Update::of(*with, message));
                update.sent_to += 1;
                update.delivered += usize::from(message.state == State::Delivered);
            }
        }
        theirs.extend(ours.into_values());
        theirs.sort_by_key(|update| core::cmp::Reverse(update.at));
        theirs
    }

    /// Whether an update from this contact is taken in. Otherwise it is dropped, and nothing is sent back.
    pub(crate) fn wants_update(&self, from: Identity) -> bool {
        self.contacts.get(&from).is_some_and(|contact| {
            !contact.updates.hidden
                && contact.check_agreed().is_ok()
                && contact.standing(from) != Standing::Blocked
        })
    }

    /// It ends at the earlier of a day after it arrived and a day after it was written. One that arrives later than
    /// that is never shown, and only its place stays.
    pub(crate) fn limit_update(&mut self, from: Identity, of: EventId, at: u64, now: u64) {
        let contact = self.contacts.get_mut(&from);
        let Some((position, message)) = contact.and_then(|contact| contact.find(of)) else {
            return;
        };
        // A later piece changes nothing.
        if message.state != State::Received || message.notes.update.is_some() {
            return;
        }
        let ends_at = now
            .saturating_add(UPDATE_LIFE)
            .min(at.saturating_add(UPDATE_LIFE));
        message.notes.update = Some(of);
        message.notes.ends_at = ends_at.max(2);
        self.unsaved.mark(Part::Notes(from, position));
        if ends_at <= now {
            self.erase_ended(now);
        }
    }
}
