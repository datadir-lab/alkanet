// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What is known about a message besides its content, and how it is saved.

use crate::forwarding::Origin;
use crate::records;
use alkanet_envelope_core::{EventId, FormatError, Reader, Writer};
use alloc::string::String;

/// What was said about a message since it was written.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notes {
    /// The message that this one answers. It may be missing here.
    pub answers: Option<EventId>,
    /// Our reaction, or empty.
    pub ours: String,
    /// The reaction of the contact, or empty.
    pub theirs: String,
    /// When they reacted, by their clock.
    pub theirs_at: u64,
    /// When the author changed it last, by their clock. 0 if never.
    pub changed_at: u64,
    /// Whether we want to find it again. Nobody is told.
    pub is_starred: bool,
    /// When it disappears, by our clock. 0 if it stays.
    pub ends_at: u64,
    /// Whether it was taken back or deleted. Then nothing of it is left.
    pub is_gone: bool,
    /// Whether it was passed on.
    pub origin: Origin,
    /// Whether it can be opened once. If it is also gone, it was.
    pub is_once: bool,
    /// The update that this is a copy of, see ADR-0066. Our own copies share one; one from a contact has its
    /// own ID. It is never sent.
    pub update: Option<EventId>,
}

impl Notes {
    pub(crate) fn write(&self) -> Writer {
        let writer = records::write()
            .sized(self.ours.as_bytes())
            .sized(self.theirs.as_bytes())
            .number(self.theirs_at)
            .number(self.changed_at)
            .byte(self.signs());
        let writer = match self.ends_at {
            0 => writer,
            ends_at => writer.number(ends_at),
        };
        // An update answers nothing.
        match self.update.or(self.answers) {
            Some(id) => writer.fixed(&id.0),
            None => writer,
        }
    }

    fn signs(&self) -> u8 {
        let ends = self.ends_at != 0;
        let signs = [
            self.is_gone,
            self.is_starred,
            ends,
            self.is_once,
            self.origin == Origin::Forwarded,
            self.update.is_some(),
        ]
        .map(u8::from);
        let signs = signs.into_iter().enumerate();
        signs.fold(0, |all, (bit, sign)| all | sign << bit)
    }

    pub(crate) fn read(value: &mut Reader<'_>) -> Result<Self, FormatError> {
        let (ours, theirs) = (value.text()?, value.text()?);
        let (theirs_at, changed_at) = (value.number()?, value.number()?);
        let is = value.byte()?;
        let ends_at = if is & 4 == 0 { 0 } else { value.number()? };
        let id = if value.is_empty() {
            None
        } else {
            Some(EventId(value.fixed()?))
        };
        let is_update = is & 32 != 0;
        Ok(Self {
            ours,
            theirs,
            theirs_at,
            changed_at,
            is_gone: is & 1 != 0,
            is_starred: is & 2 != 0,
            is_once: is & 8 != 0,
            origin: if is & 16 == 0 {
                Origin::Written
            } else {
                Origin::Forwarded
            },
            ends_at,
            answers: id.filter(|_| !is_update),
            update: id.filter(|_| is_update),
        })
    }
}
