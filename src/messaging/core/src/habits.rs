// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! How the app protects this device while nobody uses it. Nobody is told. See ADR-0049.

use crate::client::Client;
use crate::records::Part;
use alkanet_crypto_core::Sessions;
use alkanet_envelope_core::FormatError;

/// After how long without use the app locks. The numbers are saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pause {
    Short = 1,
    Hour = 2,
}

impl Pause {
    #[must_use]
    pub const fn seconds(self) -> u64 {
        match self {
            Self::Short => 5 * 60,
            Self::Hour => 60 * 60,
        }
    }
}

const HIDDEN: u8 = 16;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Habits {
    /// `None` if the app locks only when it is told to.
    pub pause: Option<Pause>,
    /// Whether the list of chats leaves out what was written.
    pub hides_messages: bool,
}

impl Habits {
    pub(crate) fn number(self) -> u8 {
        let pause = self.pause.map_or(0, |pause| pause as u8);
        pause | if self.hides_messages { HIDDEN } else { 0 }
    }

    pub(crate) const fn from_number(number: u8) -> Result<Self, FormatError> {
        let pause = match number & !HIDDEN {
            0 => None,
            1 => Some(Pause::Short),
            2 => Some(Pause::Hour),
            _ => return Err(FormatError::Invalid),
        };
        Ok(Self {
            pause,
            hides_messages: number & HIDDEN != 0,
        })
    }
}

impl<S: Sessions> Client<S> {
    pub const fn habits(&self) -> Habits {
        self.habits
    }

    pub fn set_habits(&mut self, habits: Habits) {
        self.habits = habits;
        self.unsaved.mark(Part::Profile);
    }
}
