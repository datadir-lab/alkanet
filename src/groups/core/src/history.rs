// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Each message names the last message its author saw from each member, themselves included: its place in
//! the author's history. Two different messages at one place mean the author told different people different
//! things, and a [`Diverged`] note comes out. A message that never arrived is no note (ADR-0056, T160).

use alkanet_crypto_core::PublicKey;
use alloc::collections::BTreeMap;
use alloc::vec::Vec;

/// Chosen at random by the author of a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MessageId(pub [u8; 16]);

/// The last message that the author saw from one member.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Seen {
    pub member: PublicKey,
    pub last: MessageId,
}

/// A message in a group, as any member got it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub author: PublicKey,
    pub id: MessageId,
    pub seen: Vec<Seen>,
    pub content: Vec<u8>,
}

/// The author sent two different messages at the same place of their history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diverged {
    pub author: PublicKey,
    pub first: MessageId,
    pub second: MessageId,
}

/// The messages of a group that this client has, with their places.
#[derive(Clone, Debug, Default)]
pub struct History {
    messages: BTreeMap<(PublicKey, MessageId), (Vec<Seen>, Vec<u8>)>,
}

impl History {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Notes a message, whether sent to us or shown to us by another member. Gives a note if it conflicts
    /// with one we have: the same ID with other content or another place, or another ID at the same place
    /// with other content.
    pub fn record(&mut self, message: Message) -> Option<Diverged> {
        let mut seen = message.seen;
        seen.sort();
        seen.dedup_by(|a, b| a.member == b.member);
        let key = (message.author.clone(), message.id);
        if let Some((place, content)) = self.messages.get(&key) {
            let note = Diverged {
                author: message.author,
                first: message.id,
                second: message.id,
            };
            return (*place != seen || *content != message.content).then_some(note);
        }
        let conflict = self
            .messages
            .iter()
            .find(|((author, _), (place, content))| {
                *author == message.author && *place == seen && *content != message.content
            });
        let note = conflict.map(|((_, first), _)| Diverged {
            author: message.author.clone(),
            first: *first,
            second: message.id,
        });
        self.messages.insert(key, (seen, message.content));
        note
    }
}
