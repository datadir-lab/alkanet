// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Who gets what: one copy of a message for each member, and for a file a separate ID and key for each
//! member among unused IDs, so that a relay cannot tell who belongs together or how many they are (ADR-0056).

use alkanet_crypto_core::{PublicKey, Random};
use alloc::vec::Vec;
use core::fmt;

/// A file plan always has this many IDs, whatever the number of members.
pub const FILE_SLOTS: usize = crate::MAX_MEMBERS;

/// One copy of a message, sent to one member only through the chat with them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MessageCopy {
    pub to: PublicKey,
    pub message: Vec<u8>,
}

/// A copy for each member except the author.
#[must_use]
pub fn send_plan<'a>(
    members: impl IntoIterator<Item = &'a PublicKey>,
    author: &PublicKey,
    message: &[u8],
) -> Vec<MessageCopy> {
    let mut members: Vec<&PublicKey> = members.into_iter().filter(|m| *m != author).collect();
    members.sort();
    members.dedup();
    let copy = |to: &PublicKey| MessageCopy {
        to: to.clone(),
        message: message.to_vec(),
    };
    members.into_iter().map(copy).collect()
}

/// The key one member gets for a file. Debug shows nothing of it.
#[derive(Clone, PartialEq, Eq)]
pub struct FileKey(pub [u8; 32]);

impl fmt::Debug for FileKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("FileKey(..)")
    }
}

/// One ID under which the file can be fetched. An unused one has no reader.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileSlot {
    pub id: [u8; 16],
    pub reader: Option<(PublicKey, FileKey)>,
}

/// [`FILE_SLOTS`] distinct IDs in random order: one with a key for each member, the rest unused. The author
/// gets one too, for their other devices. `None` if there are more members than slots.
#[must_use]
pub fn file_plan(members: &[PublicKey], random: &mut dyn Random) -> Option<Vec<FileSlot>> {
    let mut readers = members.to_vec();
    readers.sort();
    readers.dedup();
    if readers.len() > FILE_SLOTS {
        return None;
    }
    let mut slots: Vec<FileSlot> = Vec::with_capacity(FILE_SLOTS);
    let mut readers = readers.into_iter();
    while slots.len() < FILE_SLOTS {
        let mut id = [0; 16];
        random.fill(&mut id);
        if slots.iter().any(|slot| slot.id == id) {
            continue;
        }
        let reader = readers.next().map(|member| {
            let mut key = FileKey([0; 32]);
            random.fill(&mut key.0);
            (member, key)
        });
        slots.push(FileSlot { id, reader });
    }
    shuffle(&mut slots, random);
    Some(slots)
}

/// Fisher and Yates, with an unbiased choice at each step.
fn shuffle<T>(items: &mut [T], random: &mut dyn Random) {
    for last in (1..items.len()).rev() {
        let other = below(u32::try_from(last + 1).unwrap_or(u32::MAX), random);
        items.swap(last, usize::try_from(other).unwrap_or(last));
    }
}

fn below(bound: u32, random: &mut dyn Random) -> u32 {
    let limit = u32::MAX - u32::MAX % bound;
    loop {
        let mut bytes = [0; 4];
        random.fill(&mut bytes);
        let value = u32::from_be_bytes(bytes);
        if value < limit {
            return value % bound;
        }
    }
}
