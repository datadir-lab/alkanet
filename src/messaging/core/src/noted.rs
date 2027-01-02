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
    /// When one of our devices reacted, by its clock. 0 if saved before we kept it.
    pub ours_at: u64,
    /// The event of that reaction. Of two with the same time, the higher one counts on every device.
    pub ours_event: [u8; 16],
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
        let writer = match self.ours_at {
            0 => writer,
            at => writer.number(at).fixed(&self.ours_event),
        };
        match self.answers {
            Some(answers) => writer.fixed(&answers.0),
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
            self.ours_at != 0,
        ]
        .map(u8::from);
        let low = signs[0] | signs[1] << 1 | signs[2] << 2 | signs[3] << 3;
        low | signs[4] << 4 | signs[5] << 5
    }

    pub(crate) fn read(value: &mut Reader<'_>) -> Result<Self, FormatError> {
        let (ours, theirs) = (value.text()?, value.text()?);
        let (theirs_at, changed_at) = (value.number()?, value.number()?);
        let is = value.byte()?;
        let ends_at = if is & 4 == 0 { 0 } else { value.number()? };
        let (ours_at, ours_event) = if is & 32 == 0 {
            (0, [0; 16])
        } else {
            (value.number()?, value.fixed()?)
        };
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
            ours_at,
            ours_event,
            answers: if value.is_empty() {
                None
            } else {
                Some(EventId(value.fixed()?))
            },
        })
    }
}
